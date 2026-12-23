use crate::*;
use gostd::strings;

/// SharedSize is how many bytes of formula text, at least, DecideShared
/// writes out for the members of shared group g under edit e: nothing for
/// a group that stays shared, whole or in the two parts its own sheet's
/// edit cuts it into, else each plain formula and each new master once.
/// It is reckoned from the numbers of the references, without writing a
/// text, and stops as soon as it is over room. A group DecideShared may
/// refuse counts nothing.
pub fn shared_size(g: &Group, sh: &Sheets, e: &Edit, room: i64) -> i64 {
    size_known(g, sh, e, room).unwrap_or(0)
}

/// TranslatedSize is how many bytes translate(text, from, c) makes for all
/// of cells together, reckoned without writing them; it stops as soon as
/// it is over room. It is 0 when translate refuses one it comes to.
pub fn translated_size(text: &str, from: FormulaCell, cells: &[FormulaCell], room: i64) -> i64 {
    let g = Group {
        master: from,
        text: text.into(),
        ..Default::default()
    };
    let e = Edit::default();
    let a = new_alike(&g, &Sheets::default(), &e, false);
    let mut size = 0;
    for c in cells {
        size += text.len() as i64;
        for r in &a.refs {
            let Some(to) = translated(r.r, c.row - from.row, c.col - from.col) else {
                return 0;
            };
            if to != r.r {
                size += r.prefix + text_len(&to) - r.text;
            }
        }
        if size > room {
            break;
        }
    }
    size
}

/// size_known is shared_size, None where it cannot be told.
fn size_known(g: &Group, sh: &Sheets, e: &Edit, room: i64) -> Option<i64> {
    let members = group_members(g).ok()?;
    if e.check().is_err() || sh.own.is_empty() {
        return None;
    }
    let on_sheet = strings::equal_fold(&sh.own, &e.sheet);
    let master = FormulaCell {
        row: g.master.row,
        col: g.master.col,
        ..Default::default()
    };
    let alike = new_alike(g, sh, e, on_sheet);
    if !alike.ok {
        return None;
    }
    let a = Reach {
        alike,
        master,
        edit: e,
        on_sheet,
    };
    if a.reads(&members, master)? {
        return Some(0);
    }
    let written = if on_sheet {
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for &c in &members {
            match a.moved(c) {
                None => {}
                Some(m2) if m2 == c => before.push(c),
                Some(_) => after.push(c),
            }
        }
        let mut split = true;
        for side in [&before, &after] {
            if let Some(&first) = side.first() {
                split &= a.reads(side, first)?;
            }
        }
        if split {
            return Some(0);
        }
        before.append(&mut after);
        before
    } else {
        let runs = a.alike.runs(&members);
        runs.iter().filter_map(|run| run.first().copied()).collect()
    };
    let refs = &a.alike.refs;
    let fixed = g.text.len() as i64 - refs.iter().map(|r| r.text).sum::<i64>();
    let mut size = 0;
    for c in written {
        size += fixed;
        for r in refs {
            size += a.size(r, c)?;
        }
        if size > room {
            break;
        }
    }
    Some(size)
}

/// Reach is what the members of a shared group read after an edit, told
/// from the numbers of the references alone.
pub(crate) struct Reach<'a> {
    pub(crate) alike: Alike<'a>,
    pub(crate) master: FormulaCell,
    pub(crate) edit: &'a Edit,
    pub(crate) on_sheet: bool,
}

impl Reach<'_> {
    /// moved is c's place after the edit, None for one the edit deletes.
    fn moved(&self, c: FormulaCell) -> Option<FormulaCell> {
        if !self.on_sheet {
            return Some(c);
        }
        let r = Range {
            kind: RangeKind::Cells,
            from: c,
            to: c,
            single: true,
        };
        match shift_range(r, self.edit) {
            (r, false, None) => Some(r.from),
            _ => None,
        }
    }

    /// reads reports whether each of cells reads true after the edit from
    /// what the member master reads then, comparing references and not
    /// texts; None when that cannot be told.
    fn reads(&self, cells: &[FormulaCell], master: FormulaCell) -> Option<bool> {
        match self.alike.members(cells, &|c| self.moved(c)) {
            Likeness::Same => return Some(true),
            Likeness::Differ => return Some(false),
            Likeness::Unsure => {}
        }
        let Some(m2) = self.moved(master) else {
            return Some(false);
        };
        for &c in cells {
            let Some(c2) = self.moved(c) else {
                continue;
            };
            for r in &self.alike.refs {
                let (from, want) = (self.after(r, master)?, self.after(r, c)?);
                let reads = match (from, want) {
                    (None, None) => true,
                    (Some(from), Some(want)) => {
                        translated(from, c2.row - m2.row, c2.col - m2.col) == Some(want)
                    }
                    _ => false,
                };
                if !reads {
                    return Some(false);
                }
            }
        }
        Some(true)
    }

    /// write is what member c of the group whose master's text is src reads
    /// after the edit, shift(translate(src, master, c)), and whether the
    /// edit put #REF! into it, written from the numbers of the references;
    /// None for what only translate and shift can tell.
    pub(crate) fn write(&self, src: &str, c: FormulaCell) -> Option<(String, bool)> {
        if !self.alike.ok || !self.alike.plain {
            return None;
        }
        let mut b = String::with_capacity(src.len() + 2 * self.alike.refs.len());
        let (mut at, mut gained) = (0, false);
        for r in &self.alike.refs {
            let to = self.after(r, c)?;
            if to == Some(r.r) {
                // The same place; as it is written unless it moved there and
                // back.
                let (dr, dc) = (c.row - self.master.row, c.col - self.master.col);
                if translated(r.r, dr, dc) == to {
                    continue;
                }
            }
            b.push_str(&src[at..(r.pos + r.prefix) as usize]);
            at = (r.pos + r.text) as usize;
            if let Some(to) = to {
                to.write(&mut b);
            } else {
                b.push_str("#REF!");
                gained = true;
            }
        }
        b.push_str(&src[at..]);
        Some((b, gained))
    }

    /// after is what member c reads by r after the edit, Some(None) when the
    /// edit deletes it; None when the edit or c's distance may refuse it.
    fn after(&self, r: &AlikeRef, c: FormulaCell) -> Option<Option<Range>> {
        let from = translated(r.r, c.row - self.master.row, c.col - self.master.col)?;
        if !r.edited {
            return Some(Some(from));
        }
        let (moved, gone, past) = shift_range(from, self.edit);
        if past.is_some() || r.span && (gone || moved != from) {
            return None;
        }
        Some((!gone).then_some(moved))
    }

    /// size is the length of r's text as member c has it after the edit;
    /// None is after's.
    fn size(&self, r: &AlikeRef, c: FormulaCell) -> Option<i64> {
        let Some(to) = self.after(r, c)? else {
            return Some(r.prefix + "#REF!".len() as i64);
        };
        let size = r.prefix + text_len(&to);
        // Never moved, or moved and moved back, which may spell it otherwise.
        Some(if to == r.r { size.min(r.text) } else { size })
    }
}

/// translated is r with its relative coordinates moved by dr rows and dc
/// columns, as Translate moves them; None when one leaves the grid.
fn translated(r: Range, dr: i64, dc: i64) -> Option<Range> {
    let moved = |mut c: FormulaCell| {
        if r.kind != RangeKind::Cols {
            c.row += if c.row_abs { 0 } else { dr };
            if !(1..=MAX_ROWS).contains(&c.row) {
                return None;
            }
        }
        if r.kind != RangeKind::Rows {
            c.col += if c.col_abs { 0 } else { dc };
            if !(1..=MAX_COLS).contains(&c.col) {
                return None;
            }
        }
        Some(c)
    };
    let from = moved(r.from)?;
    let to = if r.single { from } else { moved(r.to)? };
    Some(Range { from, to, ..r })
}

/// text_len is the length of r.string().
fn text_len(r: &Range) -> i64 {
    let one = |c: &FormulaCell| {
        let mut n = 0;
        if r.kind != RangeKind::Rows {
            let mut v = c.col;
            while v > 0 {
                v = (v - 1) / 26;
                n += 1;
            }
            n += i64::from(c.col_abs);
        }
        if r.kind != RangeKind::Cols {
            let mut v = c.row;
            while v > 0 {
                v /= 10;
                n += 1;
            }
            n += i64::from(c.row_abs);
        }
        n
    };
    if r.kind == RangeKind::Cells && r.single {
        one(&r.from)
    } else {
        one(&r.from) + 1 + one(&r.to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// written is how many bytes of text d holds: each part's once, and each
    /// plain formula.
    fn written(d: &Decision) -> i64 {
        let parts = d.parts.iter().filter(|_| d.kind != DecisionKind::Keep);
        let texts = parts.map(|p| p.text.len());
        let n: usize = texts.chain(d.children.iter().map(|c| c.text.len())).sum();
        n as i64
    }

    /// edit is an edit of sheet S.
    fn edit(kind: EditKind, at: i64, count: i64) -> Edit {
        Edit {
            sheet: "S".into(),
            kind,
            at,
            count,
        }
    }

    // shared_size is the length of what decide_shared writes, on the edited
    // sheet and on another.
    #[test]
    fn sizes() {
        use EditKind::{DeleteRows, InsertRows};
        for (own, text, e, want) in [
            ("S", "A1+1", edit(InsertRows, 3, 1), 0),
            ("S", "A3", edit(InsertRows, 5, 1), 6 * 2),
            ("S", "A$2+A3", edit(InsertRows, 5, 1), 6 * 6),
            ("O", "S!A3", edit(InsertRows, 5, 1), 4 + 4),
            ("O", "S!A3&s!b9", edit(DeleteRows, 9, 1), 12 + 9),
            ("O", "Q!A3", edit(InsertRows, 5, 1), 0),
        ] {
            let ref_ = parse_range("B1:B6").unwrap();
            let g = Group {
                ref_,
                master: ref_.from,
                text: text.into(),
                members: None,
            };
            let sh = Sheets {
                own: own.into(),
                order: vec!["S".into(), "O".into(), "Q".into()],
            };
            assert_eq!(shared_size(&g, &sh, &e, i64::MAX), want, "{text} on {own}");
            if want > 0 {
                let d = decide_shared(&g, &sh, &e).unwrap();
                assert_eq!(written(&d), want, "{text} on {own}");
            }
        }
    }

    // On made-up groups shared_size is never more than what is written, and
    // all of it but for a group split in two on its own sheet; and write
    // writes what shift and translate do.
    #[test]
    fn never_more_than_written() {
        const REFS: &[&str] = &[
            "A1",
            "$A4",
            "A$5",
            "$A$6",
            "B2:C4",
            "B$2:C9",
            "A:C",
            "$2:5",
            "a7",
            "S!A5",
            "'S'!$B3:C$7",
            "O!C3",
            "[1]S!A4",
            "#REF!",
            "S!#REF!",
            "Z10",
            "S:O!A3",
            "A1048570",
            "XFA2",
            "C5:B2",
            "SUM(S!A1:A9)",
            "\"A1\"",
            "x_1",
            "A5:INDEX(A:A,3)",
            "x_1:B7",
            "(A5,b6)",
            "A5:B6 B5:C9",
            "-S!A6%",
            "IF(a5>S!C6,\"é\",B$7)",
            "{1,2}*Z9",
            "S!A9^2",
            "T[#All]",
            "A5+)",
            "B6&\"y",
            "$XFC1048000",
        ];
        const KINDS: [EditKind; 4] = [
            EditKind::InsertRows,
            EditKind::DeleteRows,
            EditKind::InsertCols,
            EditKind::DeleteCols,
        ];
        let mut state = 7u64;
        let mut next = |n: usize| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as usize % n
        };
        let (mut exact, mut total) = (0, 0);
        let mut wrote = 0;
        for _ in 0..20000 {
            let texts: Vec<_> = (0..1 + next(4)).map(|_| REFS[next(REFS.len())]).collect();
            let mut members = Vec::new();
            for row in 4..13 {
                for col in 5..7 {
                    if next(4) > 0 {
                        members.push(FormulaCell {
                            row,
                            col,
                            ..Default::default()
                        });
                    }
                }
            }
            let Some(&master) = members.first() else {
                continue;
            };
            let g = Group {
                ref_: parse_range("E4:F12").unwrap(),
                master,
                text: texts.join("+"),
                members: Some(members),
            };
            let sh = Sheets {
                own: ["S", "O"][next(2)].into(),
                order: vec!["S".into(), "O".into()],
            };
            let e = edit(KINDS[next(4)], 1 + next(12) as i64, 1 + next(3) as i64);
            let on_sheet = sh.own == e.sheet;
            let a = Reach {
                alike: new_alike(&g, &sh, &e, on_sheet),
                master,
                edit: &e,
                on_sheet,
            };
            for &c in g.members.iter().flatten() {
                let Some(got) = a.write(&g.text, c) else {
                    continue;
                };
                wrote += 1;
                let old = translate(&g.text, master, c).unwrap();
                let want = shift(&old, &sh, &e).unwrap();
                let gained = strings::count(&want, "#REF!") > strings::count(&old, "#REF!");
                assert_eq!(got, (want, gained), "{g:?} on {}, {e:?}, {c:?}", sh.own);
            }
            let members = g.members.as_deref().unwrap_or_default();
            let texts: Result<Vec<_>, _> = members
                .iter()
                .map(|&c| translate(&g.text, master, c))
                .collect();
            let sum = texts.map_or(0, |t| t.iter().map(String::len).sum());
            assert_eq!(
                translated_size(&g.text, master, members, i64::MAX),
                sum as i64,
                "{g:?}"
            );
            let size = shared_size(&g, &sh, &e, i64::MAX);
            let Ok(d) = decide_shared(&g, &sh, &e) else {
                continue;
            };
            let want = written(&d);
            assert!(size <= want, "{g:?} on {}, {e:?}: {size}, {want}", sh.own);
            if validate(&g.text).is_ok() {
                total += 1;
                exact += i64::from(size == want);
            } else {
                assert_eq!(size, 0, "{g:?}");
            }
            if size > want / 2 {
                assert!(shared_size(&g, &sh, &e, want / 2) > want / 2, "{g:?}");
            }
        }
        assert!(wrote >= 20000, "only {wrote} texts written");
        assert!(exact >= total * 9 / 10, "only {exact} of {total} exact");
    }
}
