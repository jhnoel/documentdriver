use crate::*;
use gostd::strings::equal_fold;
use xlsx_formula::{Edit, EditKind};
use xlsx_ops::{Lines, Unit, UnitKind};

/// rebase moves the units earlier ops reported, and the aliases, through
/// one op's structural edits and sheet renames, in order. A range on the
/// edited sheet moves as the edit moves its rows or columns and shrinks
/// where a delete cuts it; one a delete removes whole is dropped (its
/// cells no longer exist). A rename renames the sheet in every range,
/// sheet and sheet-scoped name unit and in every alias.
pub(crate) fn rebase(res: &mut ApplyResult, shifted: &[Edit], renamed: &[[String; 2]]) {
    for e in shifted {
        res.units.retain_mut(|u| {
            u.kind != UnitKind::UnitRange || !equal_fold(&u.sheet, &e.sheet) || shift_unit(u, e)
        });
    }
    for [old, name] in renamed {
        for u in &mut res.units {
            match u.kind {
                UnitKind::UnitRange if equal_fold(&u.sheet, old) => {
                    u.sheet.clone_from(name);
                    u.id = u.range_id();
                }
                UnitKind::UnitSheet if equal_fold(&u.sheet, old) => {
                    u.sheet.clone_from(name);
                    u.id = xlsx_model::sheet_id(name);
                }
                UnitKind::UnitName => u.id = rename_name_id(&u.id, old, name),
                _ => {}
            }
        }
        let old = xlsx_model::sheet_id(old);
        for v in res.aliases.values_mut() {
            if equal_fold(v, &old) {
                *v = xlsx_model::sheet_id(name);
            }
        }
    }
}

/// shiftUnit moves range unit u through e; false when e deletes it whole.
pub(crate) fn shift_unit(u: &mut Unit, e: &Edit) -> bool {
    let rows = is_row_edit(e);
    if u.lines == if rows { Lines::Columns } else { Lines::Rows } {
        return true; // whole lines across the edit stay whole
    }
    let (mut lo, mut hi) = if rows { (u.r1, u.r2) } else { (u.c1, u.c2) };
    match e.kind {
        EditKind::InsertRows | EditKind::InsertCols => {
            if lo >= e.at {
                lo += e.count;
            }
            if hi >= e.at {
                hi += e.count;
            }
        }
        EditKind::DeleteRows | EditKind::DeleteCols => {
            let end = e.at + e.count - 1;
            // A line the delete took becomes the nearest one kept.
            let moved = |x: i64, taken: i64| match x {
                _ if x < e.at => x,
                _ if x > end => x - e.count,
                _ => taken,
            };
            (lo, hi) = (moved(lo, e.at), moved(hi, e.at - 1));
            if lo > hi {
                return false;
            }
        }
    }
    if rows {
        (u.r1, u.r2) = (lo, hi);
    } else {
        (u.c1, u.c2) = (lo, hi);
    }
    u.id = u.range_id();
    true
}

/// renameNameID renames the scope sheet of a name unit's id
/// ("name:Old!Local"). The id is parsed with model.ParseRef, which
/// splits at the last "!" outside quotes, and rebuilt with
/// model.NameID, which quotes the new sheet as a reference prefix
/// writes it; an id ParseRef refuses, or one scoped to another sheet,
/// is returned unchanged.
pub(crate) fn rename_name_id(id: &str, old: &str, name: &str) -> String {
    match xlsx_model::parse_ref(id) {
        Ok(r)
            if r.kind == xlsx_model::REF_NAME
                && !r.sheet.is_empty()
                && equal_fold(&r.sheet, old) =>
        {
            xlsx_model::name_id(name, &r.name)
        }
        _ => id.into(),
    }
}

/// dropRemoved drops what earlier ops reported on the sheets one op
/// deleted: range and sheet units on them, units of names scoped to
/// them (deleted with the sheet), and aliases naming them, so that every
/// id in the result still exists.
pub(crate) fn drop_removed(res: &mut ApplyResult, removed: &[String]) {
    for name in removed {
        let scoped = xlsx_model::name_id(name, ""); // "name:Sheet!", the prefix of its scoped names
        res.units.retain(|u| match u.kind {
            UnitKind::UnitDocument => true,
            UnitKind::UnitRange | UnitKind::UnitSheet | UnitKind::UnitTable => {
                !equal_fold(&u.sheet, name)
            }
            UnitKind::UnitName => !u
                .id
                .get(..scoped.len())
                .is_some_and(|p| equal_fold(p, &scoped)),
        });
        let sheet = xlsx_model::sheet_id(name);
        res.aliases.retain(|_, v| !equal_fold(v, &sheet));
    }
}

/// dropRemovedIDs returns ids without those on a sheet in removed: a
/// cell, range or sheet on it, or a name scoped to it. A hazard an
/// earlier op reported there names something that no longer exists.
pub(crate) fn drop_removed_ids(mut ids: Vec<String>, removed: &[String]) -> Vec<String> {
    if !removed.is_empty() {
        ids.retain(|id| {
            !xlsx_model::parse_ref(id)
                .is_ok_and(|r| removed.iter().any(|name| equal_fold(&r.sheet, name)))
        });
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(r1: i64, c1: i64, r2: i64, c2: i64) -> Unit {
        Unit {
            kind: UnitKind::UnitRange,
            id: xlsx_model::area("Budget", r1, c1, r2, c2),
            sheet: "Budget".into(),
            r1,
            c1,
            r2,
            c2,
            ..Unit::default()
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

    fn ids(res: &ApplyResult) -> Vec<&str> {
        res.units.iter().map(|u| u.id.as_str()).collect()
    }

    fn result() -> ApplyResult {
        let sheet = Unit {
            kind: UnitKind::UnitSheet,
            id: "sheet:Budget".into(),
            sheet: "Budget".into(),
            ..Unit::default()
        };
        let name = Unit {
            kind: UnitKind::UnitName,
            id: "name:Budget!Local".into(),
            ..Unit::default()
        };
        ApplyResult {
            aliases: [("b".to_string(), "sheet:Budget".to_string())].into(),
            units: vec![
                unit(3, 1, 4, 2),
                unit(1, 1, 1, 1),
                unit(5, 1, 5, 1),
                unit(4, 1, 7, 1),
                sheet,
                name,
            ],
            ..Default::default()
        }
    }

    /// The rebase of earlier units and aliases.
    #[test]
    fn rebase_moves_units_and_aliases() {
        let mut res = result();
        let shifted = [
            edit("Budget", EditKind::InsertRows, 2, 2), // A3:B4 -> A5:B6
            edit("budget", EditKind::DeleteRows, 7, 1), // A7 (was A5) goes; A6:A9 -> A6:A8
        ];
        rebase(&mut res, &shifted, &[["Budget".into(), "Q1 Budget".into()]]);
        assert_eq!(
            ids(&res),
            [
                "'Q1 Budget'!A5:B6",
                "'Q1 Budget'!A1",
                "'Q1 Budget'!A6:A8",
                "sheet:Q1 Budget",
                "name:'Q1 Budget'!Local"
            ]
        );
        assert_eq!(res.aliases["b"], "sheet:Q1 Budget");
    }

    #[test]
    fn a_delete_cuts_a_unit() {
        let cut = |lo, hi, at, count| {
            let mut u = unit(1, lo, 1, hi);
            shift_unit(&mut u, &edit("Budget", EditKind::DeleteCols, at, count))
                .then_some((u.c1, u.c2, u.id))
        };
        assert_eq!(cut(2, 5, 1, 3), Some((1, 2, "Budget!A1:B1".into())));
        assert_eq!(cut(2, 5, 4, 9), Some((2, 3, "Budget!B1:C1".into())));
        assert_eq!(cut(2, 5, 3, 2), Some((2, 3, "Budget!B1:C1".into())));
        assert_eq!(cut(2, 5, 2, 4), None);
    }

    #[test]
    fn a_deleted_sheet_takes_its_units() {
        let mut res = result();
        res.units.push(Unit {
            kind: UnitKind::UnitName,
            id: "name:Tax".into(),
            ..Unit::default()
        });
        res.units.push(Unit {
            kind: UnitKind::UnitName,
            id: "name:B\u{fc}dget!X".into(),
            ..Unit::default()
        });
        drop_removed(&mut res, &["BUDGET".into()]);
        assert_eq!(ids(&res), ["name:Tax", "name:B\u{fc}dget!X"]);
        assert!(res.aliases.is_empty());
        let refs = [
            "Budget!A1",
            "name:budget!X",
            "Other!A1",
            "name:Tax",
            "not an id",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(
            drop_removed_ids(refs, &["Budget".into()]),
            ["Other!A1", "name:Tax", "not an id"]
        );
    }
}
