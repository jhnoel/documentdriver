use crate::*;
use gostd::{Result, strings};
use std::collections::{BTreeMap, HashMap};
use xlsx_formula::{
    DecisionKind, Edit, EditKind, FormulaCell, Group, Sheets, decide_shared, shift, translate,
};

/// SharedGroup is one shared-formula group of the edited sheet before the
/// edit: its si, master cell, master text and ref, and its members
/// (master included), in document order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SharedGroup {
    pub si: i64,
    pub master: xlsx_formula::FormulaCell,
    pub text: String,
    pub ref_: xlsx_formula::Range,
    pub members: Vec<xlsx_formula::FormulaCell>,
}

/// SharedCell is what one member's <f> becomes after the edit, at its
/// post-edit cell: Shared with SI and (for a master) Ref and Text, or a
/// plain formula (Shared false) with Text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SharedCell {
    pub shared: bool,
    pub master: bool,
    /// Kept says that the group stays whole.
    pub kept: bool,
    pub si: i64,
    pub ref_: String,
    pub text: String,
}

/// PlanShared decides every group's fate under e (chunk K7b), pure:
/// formula.DecideShared per group; Keep keeps the si and writes the
/// shifted master text and ref; Split gives the first part the group's si
/// and each later part nextSI, nextSI+1, ... in group order, its own
/// master (the part's first member in row-major order) with the part's
/// text and ref, or plain formulas when no si is left for it
/// (sml.MaxSharedIndex); Unshare and Split's Children become plain
/// formulas.
/// Members a delete removes are absent from the answer. Stats.Adjusted
/// counts the texts written that differ from what the member read
/// before (a master's text, a child written out); RefErrors the cells
/// whose formula gained #REF!.
pub fn plan_shared(
    groups: &[SharedGroup],
    mut next_si: i64,
    sh: &Sheets,
    e: &Edit,
) -> Result<(BTreeMap<FormulaCell, SharedCell>, Stats)> {
    let mut out = BTreeMap::new();
    let mut adjusted = 0;
    let mut ref_errors = Vec::new();
    let on_sheet = !sh.own.is_empty() && strings::equal_fold(&sh.own, &e.sheet);
    let cols = matches!(e.kind, EditKind::InsertCols | EditKind::DeleteCols);
    let deletes = matches!(e.kind, EditKind::DeleteRows | EditKind::DeleteCols);
    for g in groups {
        let group = Group {
            ref_: g.ref_,
            master: g.master,
            text: g.text.clone(),
            members: Some(g.members.clone()),
        };
        let d = match decide_shared(&group, sh, e) {
            Ok(d) => d,
            Err(err) => {
                return unlexed(Some(&err), &mut cell_formula(&sh.own, g.master), &g.text)
                    .map(|()| Default::default());
            }
        };
        // Map surviving positions back to their original members for statistics.
        let mut original = HashMap::with_capacity(g.members.len());
        for member in &g.members {
            let c = FormulaCell {
                row: member.row,
                col: member.col,
                ..Default::default()
            };
            let mut moved = c;
            if on_sheet {
                let v = if cols { &mut moved.col } else { &mut moved.row };
                if deletes {
                    if *v >= e.at && *v < e.at + e.count {
                        continue;
                    }
                    if *v >= e.at + e.count {
                        *v -= e.count;
                    }
                } else if *v >= e.at {
                    *v += e.count;
                }
            }
            original.insert(moved, c);
        }
        // record keeps cell as what c becomes; gained says whether its formula
        // gained #REF!, None when that is not known yet.
        let mut record = |c: FormulaCell, cell: SharedCell, gained: Option<bool>| -> Result<()> {
            let before = original.get(&c).copied().unwrap_or_else(|| {
                let mut before = c;
                if on_sheet {
                    let v = if cols {
                        &mut before.col
                    } else {
                        &mut before.row
                    };
                    if deletes {
                        if *v >= e.at {
                            *v += e.count;
                        }
                    } else if *v >= e.at + e.count {
                        *v -= e.count;
                    }
                }
                before
            });
            let written = !cell.text.is_empty()
                && !(before.row == g.master.row
                    && before.col == g.master.col
                    && cell.text == g.text);
            out.insert(c, cell);
            if written {
                adjusted += 1;
            }
            let gained = match gained {
                Some(gained) => gained,
                None => {
                    let old = translate(&g.text, g.master, before)?;
                    let shifted = shift(&old, sh, e)?;
                    strings::count(&shifted, "#REF!") > strings::count(&old, "#REF!")
                }
            };
            if gained {
                ref_errors.push(c.string());
            }
            Ok(())
        };
        for (i, part) in d.parts.into_iter().enumerate() {
            let gained = part.same.then_some(part.ref_error);
            let mut si = g.si;
            if i > 0 {
                if !(0..=xlsx_sml::MAX_SHARED_INDEX).contains(&next_si) {
                    for &c in &part.members {
                        let cell = SharedCell {
                            text: translate(&part.text, part.master, c)?,
                            ..Default::default()
                        };
                        record(c, cell, gained)?;
                    }
                    continue;
                }
                si = next_si;
                next_si = next_si.wrapping_add(1);
            }
            for &c in &part.members {
                let mut cell = SharedCell {
                    shared: true,
                    kept: d.kind == DecisionKind::Keep,
                    si,
                    ..Default::default()
                };
                if c == part.master {
                    (cell.master, cell.ref_, cell.text) =
                        (true, part.ref_.string(), part.text.clone());
                }
                record(c, cell, gained)?;
            }
        }
        for child in d.children {
            record(
                child.cell,
                SharedCell {
                    text: child.text,
                    ..Default::default()
                },
                Some(child.ref_error),
            )?;
        }
    }
    Ok((
        out,
        Stats {
            adjusted: adjusted.into(),
            ref_errors: ref_errors.into(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_formula::{Range, RangeKind};

    fn cell(row: i64) -> FormulaCell {
        FormulaCell {
            row,
            col: 2,
            ..Default::default()
        }
    }

    fn group(si: i64, text: &str) -> SharedGroup {
        let ref_ = Range {
            kind: RangeKind::Cells,
            from: cell(1),
            to: cell(3),
            ..Default::default()
        };
        SharedGroup {
            si,
            master: cell(1),
            text: text.into(),
            ref_,
            members: vec![cell(1), cell(2), cell(3)],
        }
    }

    #[test]
    fn splits_a_group() {
        let sh = Sheets {
            own: "Budget".into(),
            order: vec!["Budget".into(), "Other".into()],
        };
        let e = Edit {
            sheet: "Budget".into(),
            kind: EditKind::InsertRows,
            at: 2,
            count: 1,
        };
        let (got, _) = plan_shared(&[group(0, "A2")], 5, &sh, &e).unwrap();
        assert_eq!(got[&cell(1)].text, "A3");
        let b3 = &got[&cell(3)];
        assert!(b3.shared && b3.master);
        assert_eq!((b3.text.as_str(), b3.ref_.as_str()), ("A4", "B3:B4"));
        let b4 = &got[&cell(4)];
        assert!(b4.shared && !b4.master);
        assert_eq!(b4.si, b3.si);
        assert!(!got.contains_key(&cell(2)), "a member at its pre-edit cell");
    }

    #[test]
    fn counts_ref_errors() {
        let sh = Sheets {
            own: "S".into(),
            ..Default::default()
        };
        let e = Edit {
            sheet: "S".into(),
            kind: EditKind::DeleteRows,
            at: 2,
            count: 1,
        };
        let (got, stats) = plan_shared(&[group(3, "$A$2")], 4, &sh, &e).unwrap();
        assert_eq!(
            (
                got.len(),
                stats.adjusted.get(),
                stats.ref_errors.borrow().len()
            ),
            (2, 1, 2)
        );
    }
}
