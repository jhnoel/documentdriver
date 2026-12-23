use crate::*;
use gostd::fmt::q;
use gostd::{Error, Result, strings};
use std::borrow::Cow;

/// Translate is the text of a shared-formula child: the master's text,
/// written for cell from, with every relative row and column moved by the
/// distance from from to to (absolute ones stay; a whole-column reference
/// keeps its rows and a whole-row one its columns). Every reference moves,
/// on any sheet or workbook. A coordinate pushed off the grid refuses
/// (*Refusal): a file Excel wrote never needs it.
pub fn translate(text: &str, from: FormulaCell, to: FormulaCell) -> Result<String> {
    let (dr, dc) = (to.row.wrapping_sub(from.row), to.col.wrapping_sub(from.col));
    if dr == 0 && dc == 0 {
        return Ok(text.to_string());
    }
    let mut b = String::with_capacity(text.len() + 8);
    for t in lex(text) {
        if t.kind == Kind::Ref {
            b.push_str(&translate_token(&t, dr, dc)?);
        } else {
            b.push_str(t.text);
        }
    }
    Ok(b)
}

/// translateToken returns the reference token moved by dr rows and dc columns, refusing if it leaves the sheet.
pub(crate) fn translate_token<'a>(t: &Token<'a>, dr: i64, dc: i64) -> Result<Cow<'a, str>> {
    let unchanged = Ok(Cow::Borrowed(t.text));
    let Some((pre, body)) = split_qualified(t.text) else {
        return unchanged;
    };
    let Some((r, false)) = parse_ref_body(body) else {
        return unchanged;
    };
    let moved = |c: &mut FormulaCell| {
        if r.kind != RangeKind::Cols && !c.row_abs {
            c.row = c.row.wrapping_add(dr);
        }
        if r.kind != RangeKind::Rows && !c.col_abs {
            c.col = c.col.wrapping_add(dc);
        }
        (r.kind == RangeKind::Cols || c.row >= 1 && c.row <= MAX_ROWS)
            && (r.kind == RangeKind::Rows || c.col >= 1 && c.col <= MAX_COLS)
    };
    let mut n = r;
    if !moved(&mut n.from) || !moved(&mut n.to) {
        let msg = format!(
            "reference {} leaves the sheet when moved by {dr} rows and {dc} columns",
            q(t.text)
        );
        return Err(Error::of(refuse(t.pos, msg)));
    }
    if r.single {
        n.to = n.from;
    }
    if n == r {
        return unchanged;
    }
    let mut out = pre.text;
    n.write(&mut out);
    Ok(Cow::Owned(out))
}

/// Group is a shared formula group as a worksheet holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Group {
    /// Ref is the master's ref attribute: the cells the group may cover.
    pub ref_: Range,
    /// Master is the master cell and Text its formula.
    pub master: FormulaCell,
    pub text: String,
    /// Members are the cells that carry the group's si, master included;
    /// None means every cell of Ref.
    pub members: Option<Vec<FormulaCell>>,
}

/// DecisionKind is what a structural edit does to a shared group.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum DecisionKind {
    /// Keep: the group stays one shared group; Parts holds it with its
    /// new ref, master and master text.
    #[default]
    Keep = 0,
    /// Split: the group becomes the groups in Parts (the caller gives each
    /// a fresh si after the first) and the plain formulas in Children.
    Split = 1,
    /// Unshare: every surviving member becomes a plain formula, in
    /// Children.
    Unshare = 2,
}

/// Part is one shared group after an edit, in post-edit coordinates. The
/// master is the first member in row-major order, as Excel writes it
/// (corpus groups have masters to the right of their ref's left column).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Part {
    pub ref_: Range,
    pub master: FormulaCell,
    pub text: String,
    pub members: Vec<FormulaCell>,
    /// Same says that the edit changes what every member reads alike (it
    /// was not compared member by member), and RefError, with Same, that
    /// each member's formula gains #REF!.
    pub same: bool,
    pub ref_error: bool,
}

/// Child is one member written out as a plain formula, at its post-edit
/// cell.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Child {
    pub cell: FormulaCell,
    pub text: String,
    /// RefError says that the edit put #REF! into the formula.
    pub ref_error: bool,
}

/// Decision is DecideShared's answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Decision {
    pub kind: DecisionKind,
    pub parts: Vec<Part>,
    pub children: Vec<Child>,
}

/// maxEnumerate bounds the cells DecideShared enumerates when Members is
/// nil (a whole sheet's worth of rows by one column).
pub(crate) const MAX_ENUMERATE: i64 = MAX_ROWS;

/// DecideShared says what edit e does to shared group g, by position (W1
/// of the design's library survey): a group whose members, after the
/// edit, still read their own shifted formulas when translated from the
/// shifted master is kept, with the master's text and ref shifted; else it
/// is split where the edit cuts it (the members before and after the edit
/// point, each part keeping a shared formula if it reads true; on
/// another sheet the runs of members whose references the edit reaches
/// alike); else it is unshared. Members a delete removes are dropped. The law, checked by
/// construction: every surviving member reads Shift(Translate(master,
/// member)) after the edit, whatever the decision. sh is the group's
/// sheet (Own) and the workbook's order. Errors are *Refusal: a member
/// whose formula Shift refuses refuses the group.
pub fn decide_shared(g: &Group, sh: &Sheets, e: &Edit) -> Result<Decision> {
    e.check()?;
    let members = group_members(g)?;
    let g_master = FormulaCell {
        row: g.master.row,
        col: g.master.col,
        ..Default::default()
    };
    let on_sheet = !sh.own.is_empty() && strings::equal_fold(&sh.own, &e.sheet);
    let moved = |c: FormulaCell| {
        if !on_sheet {
            return Some(c);
        }
        match shift_range(
            Range {
                kind: RangeKind::Cells,
                from: c,
                to: c,
                single: true,
            },
            e,
        ) {
            (r, false, None) => Some(r.from),
            _ => None,
        }
    };
    let reach = Reach {
        alike: new_alike(g, sh, e, on_sheet),
        master: g_master,
        edit: e,
        on_sheet,
    };
    let alike = &reach.alike;
    // wanted is what member c reads after the edit, and whether it gained
    // #REF!.
    let wanted = |c: FormulaCell| -> Result<(String, bool)> {
        if let Some(done) = reach.write(&g.text, c) {
            return Ok(done);
        }
        let old = translate(&g.text, g_master, c)?;
        let t = shift(&old, sh, e)?;
        let gained = strings::count(&t, "#REF!") > strings::count(&old, "#REF!");
        Ok((t, gained))
    };
    let child = |c: FormulaCell, cell: FormulaCell| -> Result<Child> {
        let (text, ref_error) = wanted(c)?;
        Ok(Child {
            cell,
            text,
            ref_error,
        })
    };
    // read is consistent, by position alone where that decides.
    let read = |cells: &[FormulaCell], from, m2, t2: &str| -> Result<Option<Part>> {
        match alike.members(cells, &moved) {
            Likeness::Differ => Ok(None),
            Likeness::Same => Ok(Some(Part {
                master: m2,
                text: t2.to_string(),
                members: cells.iter().filter_map(|&c| moved(c)).collect(),
                same: true,
                ref_error: wanted(from)?.1,
                ..Default::default()
            })),
            Likeness::Unsure => consistent(cells, m2, t2, &moved, &|c| Ok(wanted(c)?.0)),
        }
    };

    // Keep: the master survives and every member reads true from it.
    if let Some(m2) = moved(g_master) {
        let t2 = shift(&g.text, sh, e)?;
        if let Some(mut part) = read(&members, g_master, m2, &t2)? {
            part.ref_ = g.ref_;
            if on_sheet {
                part.ref_ = match shift_range(g.ref_, e) {
                    (r, false, None) => r,
                    _ => bounds(&part.members),
                };
            }
            return Ok(Decision {
                kind: DecisionKind::Keep,
                parts: vec![part],
                ..Default::default()
            });
        }
    }

    // Split: the members on each side of the edit point.
    if on_sheet {
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for &c in &members {
            match moved(c) {
                None => {}
                Some(m2) if m2 == c => before.push(c),
                Some(_) => after.push(c),
            }
        }
        let mut d = Decision {
            kind: DecisionKind::Split,
            ..Default::default()
        };
        let mut split = true;
        for side in [before, after] {
            let Some(&master) = side.first() else {
                continue;
            };
            let m2 = moved(master).unwrap_or(master);
            let first = child(master, m2)?;
            let Some(mut part) = read(&side, master, m2, &first.text)? else {
                split = false;
                break;
            };
            if side.len() == 1 {
                d.children.push(first);
                continue;
            }
            part.ref_ = bounds(&part.members);
            d.parts.push(part);
        }
        if split {
            return Ok(d);
        }
    }

    let mut d = Decision {
        kind: DecisionKind::Unshare,
        ..Default::default()
    };

    // On another sheet: a part for each run of members that read alike.
    if !on_sheet && alike.ok {
        for run in alike.runs(&members) {
            let Some(&master) = run.first() else {
                continue;
            };
            let first = child(master, master)?;
            if run.len() == 1 {
                d.children.push(first);
                continue;
            }
            if let Some(mut part) = read(&run, master, master, &first.text)? {
                part.ref_ = bounds(&part.members);
                d.kind = DecisionKind::Split;
                d.parts.push(part);
                continue;
            }
            for &c in &run {
                d.children.push(child(c, c)?);
            }
        }
        return Ok(d);
    }

    // Unshare.
    for &c in &members {
        if let Some(cell) = moved(c) {
            d.children.push(child(c, cell)?);
        }
    }
    Ok(d)
}

/// consistent reports whether every surviving member of members reads its
/// wanted text when translated from master m2 with text t2, and returns
/// the part (Ref unset).
pub(crate) fn consistent(
    members: &[FormulaCell],
    m2: FormulaCell,
    t2: &str,
    moved: &dyn Fn(FormulaCell) -> Option<FormulaCell>,
    want: &dyn Fn(FormulaCell) -> Result<String>,
) -> Result<Option<Part>> {
    let mut part = Part {
        master: m2,
        text: t2.to_string(),
        ..Default::default()
    };
    for &c in members {
        let Some(c2) = moved(c) else {
            continue;
        };
        let w = want(c)?;
        if !translate(t2, m2, c2).is_ok_and(|got| got == w) {
            return Ok(None);
        }
        part.members.push(c2);
    }
    Ok(Some(part))
}

/// groupMembers lists the group's members in row-major order, master
/// included.
pub(crate) fn group_members(g: &Group) -> Result<Vec<FormulaCell>> {
    let plain = |c: &FormulaCell| FormulaCell {
        row: c.row,
        col: c.col,
        ..Default::default()
    };
    let mut out: Vec<FormulaCell>;
    if let Some(members) = &g.members {
        out = members.iter().map(plain).collect();
    } else {
        let (r1, c1, r2, c2) = g.ref_.bounds();
        if (r2 - r1 + 1) * (c2 - c1 + 1) > MAX_ENUMERATE {
            let msg = format!(
                "shared group {} too large to enumerate; pass its members",
                g.ref_.string()
            );
            return Err(Error::of(refuse(0, msg)));
        }
        out = (r1..=r2)
            .flat_map(|row| {
                (c1..=c2).map(move |col| FormulaCell {
                    row,
                    col,
                    ..Default::default()
                })
            })
            .collect();
    }
    let master = plain(&g.master);
    if !out.contains(&master) {
        out.push(master);
    }
    out.sort_by_key(|c| (c.row, c.col));
    out.dedup();
    Ok(out)
}

/// bounds is the smallest area holding cells (non-empty).
pub(crate) fn bounds(cells: &[FormulaCell]) -> Range {
    let Some(first) = cells.first() else {
        return Range::default();
    };
    let (mut from, mut to) = (*first, *first);
    for c in cells {
        from.row = from.row.min(c.row);
        from.col = from.col.min(c.col);
        to.row = to.row.max(c.row);
        to.col = to.col.max(c.col);
    }
    Range {
        kind: RangeKind::Cells,
        from,
        to,
        single: from == to,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cell(s: &str) -> FormulaCell {
        parse_cell(s).unwrap()
    }

    fn sheets(own: &str) -> Sheets {
        Sheets {
            own: own.into(),
            order: vec!["S".into(), "T".into()],
        }
    }

    fn edit(sheet: &str, kind: EditKind, at: i64, count: i64) -> Edit {
        Edit {
            sheet: sheet.into(),
            kind,
            at,
            count,
        }
    }

    fn group(area: &str, text: &str) -> Group {
        let ref_ = parse_range(area).unwrap();
        Group {
            ref_,
            master: ref_.from,
            text: text.into(),
            members: None,
        }
    }

    #[test]
    fn translates() {
        for (text, from, to, want) in [
            ("A1+$B$1+B$1+$C1", "D1", "D3", "A3+$B$1+B$1+$C3"),
            ("SUM(A1:A3)", "B1", "C2", "SUM(B2:B4)"),
            ("A:A+1:1", "B1", "C2", "B:B+2:2"),
            ("Sheet2!A1+[1]S!A1", "A1", "A2", "Sheet2!A2+[1]S!A2"),
            ("\"A1\"&Rate", "A1", "A9", "\"A1\"&Rate"),
        ] {
            assert_eq!(translate(text, cell(from), cell(to)).unwrap(), want);
        }
        assert!(translate("A1048576", cell("A1"), cell("A2")).is_err());
    }

    /// Every surviving member reads, after the decision,
    /// Shift(Translate(master, member)).
    fn check_law(g: &Group, sh: &Sheets, e: &Edit, d: &Decision) {
        let mut got = std::collections::HashMap::new();
        for p in &d.parts {
            for m in &p.members {
                assert!(
                    p.ref_.contains(m.row, m.col),
                    "{m:?} outside {}",
                    p.ref_.string()
                );
                got.insert(*m, translate(&p.text, p.master, *m).unwrap());
            }
            assert_eq!(p.members.first(), Some(&p.master));
        }
        got.extend(d.children.iter().map(|c| (c.cell, c.text.clone())));
        for m in group_members(g).unwrap() {
            let mut after = m;
            if sh.own == e.sheet {
                let one = Range {
                    kind: RangeKind::Cells,
                    from: m,
                    to: m,
                    single: true,
                };
                let (r, gone, err) = shift_range(one, e);
                assert_eq!(err, None);
                if gone {
                    continue;
                }
                after = r.from;
            }
            let want = shift(&translate(&g.text, g.master, m).unwrap(), sh, e).unwrap();
            assert_eq!(got.get(&after), Some(&want), "{m:?} {e:?} {:?}", d.kind);
        }
    }

    #[test]
    fn decides() {
        let col = group("B2:B10", "A2*2");
        let far = group("B2:B10", "A10+$C$1");
        for (name, g, sh, e, want) in [
            (
                "insert above",
                &col,
                sheets("S"),
                edit("S", EditKind::InsertRows, 1, 2),
                DecisionKind::Keep,
            ),
            (
                "insert inside, same-row refs",
                &col,
                sheets("S"),
                edit("S", EditKind::InsertRows, 5, 2),
                DecisionKind::Keep,
            ),
            (
                "insert below",
                &col,
                sheets("S"),
                edit("S", EditKind::InsertRows, 20, 2),
                DecisionKind::Keep,
            ),
            (
                "insert inside, refs cross",
                &far,
                sheets("S"),
                edit("S", EditKind::InsertRows, 5, 2),
                DecisionKind::Split,
            ),
            (
                "delete master row",
                &col,
                sheets("S"),
                edit("S", EditKind::DeleteRows, 2, 1),
                DecisionKind::Split,
            ),
            (
                "delete inside",
                &col,
                sheets("S"),
                edit("S", EditKind::DeleteRows, 5, 2),
                DecisionKind::Keep,
            ),
            (
                "other sheet, extent not cut",
                &col,
                sheets("T"),
                edit("S", EditKind::InsertRows, 5, 1),
                DecisionKind::Keep,
            ),
            (
                "insert column before",
                &col,
                sheets("S"),
                edit("S", EditKind::InsertCols, 1, 1),
                DecisionKind::Keep,
            ),
            (
                "insert column between ref and group",
                &col,
                sheets("S"),
                edit("S", EditKind::InsertCols, 2, 1),
                DecisionKind::Keep,
            ),
        ] {
            let d = decide_shared(g, &sh, &e).unwrap();
            assert_eq!(d.kind, want, "{name}");
            check_law(g, &sh, &e, &d);
        }
        // A group on another sheet whose referenced extent the edit cuts.
        let (g, sh, e) = (
            group("B1:B6", "S!A1"),
            sheets("T"),
            edit("S", EditKind::InsertRows, 3, 1),
        );
        let d = decide_shared(&g, &sh, &e).unwrap();
        assert_eq!(d.kind, DecisionKind::Split);
        check_law(&g, &sh, &e, &d);
    }

    #[test]
    fn decisions_keep_the_law() {
        let sparse = Some(vec![cell("C3"), cell("C5"), cell("C9")]);
        for g in [
            group("C3:C12", "A3+B$1+SUM($A$1:A3)"),
            group("C3:F3", "C2*2+T!C1"),
            group("C3:E6", "A1+B10"),
            Group {
                members: sparse,
                ..group("C3:C9", "C9")
            },
        ] {
            for kind in [
                EditKind::InsertRows,
                EditKind::DeleteRows,
                EditKind::InsertCols,
                EditKind::DeleteCols,
            ] {
                for at in 1..=13 {
                    for n in [1, 2, 5] {
                        let e = edit("S", kind, at, n);
                        let d = decide_shared(&g, &sheets("S"), &e).unwrap();
                        check_law(&g, &sheets("S"), &e, &d);
                    }
                }
            }
        }
    }

    // Whatever the references and the edit: every member left reads what it
    // read before, and the decision says which gained #REF!.
    #[test]
    fn decides_by_position() {
        const REFS: [&str; 24] = [
            "A6", "$A$6", "A$7", "$B9", "A5:B8", "$A$5:A6", "A$8:B9", "A6:$A$12", "6:9", "$7:9",
            "A:C", "$B:D", "S!A6", "S!$A$6", "S!A5:A9", "T!A6", "T!$A6", "[1]S!A6", "A:A",
            "S:T!A2", "#REF!A6", "Tbl[x]", "S!A$6:A8", "a6",
        ];
        let mut state = 1u64;
        let mut below = |n: i64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 8) as i64 % n
        };
        let mut same = 0;
        for _ in 0..20000 {
            let text: Vec<&str> = (0..1 + below(3))
                .map(|_| REFS[below(24) as usize])
                .collect();
            let kinds = [
                EditKind::InsertRows,
                EditKind::DeleteRows,
                EditKind::InsertCols,
                EditKind::DeleteCols,
            ];
            let e = edit("S", kinds[below(4) as usize], 1 + below(14), 1 + below(3));
            let sh = sheets(["S", "T"][below(2) as usize]);
            let master = FormulaCell {
                row: 1 + below(9),
                col: 1 + below(5),
                ..Default::default()
            };
            let (h, w) = (below(8), below(3));
            let members = (0..=h).flat_map(|r| {
                (0..=w).map(move |c| FormulaCell {
                    row: master.row + r,
                    col: master.col + c,
                    ..Default::default()
                })
            });
            let g = Group {
                master,
                text: text.join("+"),
                members: Some(members.collect()),
                ..Default::default()
            };
            let refused = group_members(&g).unwrap().into_iter().any(|m| {
                let one = Range {
                    kind: RangeKind::Cells,
                    from: m,
                    to: m,
                    single: true,
                };
                !(sh.own == e.sheet && shift_range(one, &e).1)
                    && translate(&g.text, g.master, m)
                        .and_then(|t| shift(&t, &sh, &e))
                        .is_err()
            });
            let d = decide_shared(&g, &sh, &e);
            assert_eq!(d.is_err(), refused, "{g:?} {e:?}");
            let Ok(mut d) = d else {
                continue;
            };
            same += d.parts.iter().filter(|p| p.same).count();
            if d.kind == DecisionKind::Keep {
                d.parts[0].ref_ = bounds(&d.parts[0].members);
            }
            for p in d.parts.iter().filter(|p| p.same) {
                let old = strings::count(&g.text, "#REF!");
                assert_eq!(p.ref_error, strings::count(&p.text, "#REF!") > old);
            }
            check_law(&g, &sh, &e, &d);
        }
        assert!(same > 1000, "{same}");
    }
}
