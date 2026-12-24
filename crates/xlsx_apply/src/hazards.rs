use crate::*;
use gostd::strings::equal_fold;
use std::any::Any;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use xlsx_formula::RangeKind;
use xlsx_model::{REF_NAME, REF_RANGE, parse_ref};
use xlsx_ops::{Unit, UnitKind};

// A hazard's id is an address in the document the plan leaves (ruling
// C12): a ref_error an earlier op reported follows every later insert,
// delete and rename of the plan, as changed units do (rebase), and one
// whose cell, range or name a later op removed is dropped.

/// followIDs returns the ref_error ids earlier ops reported, moved
/// through what one op did (env): its structural edits, its sheet
/// renames and the names it deleted. A cell or range on a sheet an edit
/// shifts moves as a changed range does (shiftUnit: a range a delete
/// cuts shrinks, one it removes whole goes); a renamed sheet's cells,
/// ranges and scoped names take the new name; a name the op deleted
/// goes. Ids on a sheet the op deleted are dropRemovedIDs'.
pub(crate) fn follow_ids(ids: Vec<String>, env: &Reported) -> Vec<String> {
    if env.shifted.is_empty() && env.renamed.is_empty() && env.deleted.is_empty() {
        return ids;
    }
    let names = env
        .deleted
        .iter()
        .filter_map(|d| parse_ref(d).ok())
        .filter(|r| r.kind == REF_NAME);
    let gone = names
        .map(|r| unit_key(REF_NAME, &r.sheet, &r.name))
        .collect();
    ids.into_iter()
        .filter_map(|id| follow_id(id, env, &gone))
        .collect()
}

/// followID is followIDs for one id; None when the op removed what it
/// names. An id that does not parse, or that nothing the op did reaches,
/// is returned as it is.
pub(crate) fn follow_id(mut id: String, env: &Reported, gone: &HashSet<String>) -> Option<String> {
    let Ok(r) = parse_ref(&id) else {
        return Some(id);
    };
    if r.kind == REF_NAME {
        if gone.contains(&unit_key(REF_NAME, &r.sheet, &r.name)) {
            return None;
        }
        for [old, name] in &env.renamed {
            id = rename_name_id(&id, old, name);
        }
        return Some(id);
    }
    if r.kind != REF_RANGE {
        return Some(id);
    }
    let mut moved = false;
    let (mut sheet, mut range) = (r.sheet, r.range);
    if range.kind == RangeKind::Cells {
        let (r1, c1, r2, c2) = range.bounds();
        let mut u = Unit {
            kind: UnitKind::UnitRange,
            sheet: sheet.clone(),
            r1,
            c1,
            r2,
            c2,
            ..Unit::default()
        };
        for e in env.shifted.iter().filter(|e| equal_fold(&sheet, &e.sheet)) {
            if !shift_unit(&mut u, e) {
                return None;
            }
            moved = true;
        }
        if moved {
            let cell = |row, col| xlsx_formula::FormulaCell {
                row,
                col,
                ..Default::default()
            };
            let single = u.r1 == u.r2 && u.c1 == u.c2;
            range = xlsx_formula::Range {
                kind: RangeKind::Cells,
                from: cell(u.r1, u.c1),
                to: cell(u.r2, u.c2),
                single,
            };
        }
    }
    for [old, name] in &env.renamed {
        if equal_fold(&sheet, old) {
            sheet.clone_from(name);
            moved = true;
        }
    }
    Some(if moved {
        xlsx_model::qualified(&sheet, range)
    } else {
        id
    })
}

impl Origins {
    /// goneSheets returns the names (as they were when deleted) of the
    /// sheets one op deleted that the input had: a reference to one of them
    /// that the plan leaves, while no sheet of the output takes its name, is
    /// a dead_reference (ruling C10). A sheet the plan made is left out (a
    /// location naming it named a sheet the input lacked).
    pub(crate) fn gone_sheets(&self, removed: &[String]) -> Vec<String> {
        removed
            .iter()
            .filter(|name| self.sheet(name).is_some())
            .cloned()
            .collect()
    }
}

/// danglingHazards returns the dead_reference hazards of the plan's end
/// state ws (ruling C10): the references ops.DanglingLinks finds to the
/// sheets in gone that no sheet of ws is called, each once (by id and
/// detail), new.
pub(crate) fn dangling_hazards(
    ws: &Rc<xlsx_edit::Workspace>,
    gone: &[String],
) -> Vec<plan::Hazard> {
    let missing: Vec<String> = gone
        .iter()
        .filter(|name| ws.sheet_ref(name).is_none())
        .cloned()
        .collect();
    if missing.is_empty() {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for l in xlsx_ops::dangling_links(ws, &missing) {
        if seen.insert(l.clone()) {
            out.push(plan::Hazard {
                kind: "dead_reference".into(),
                at: l.id,
                new: true,
                detail: l.detail,
                ..Default::default()
            });
        }
    }
    out
}

/// refErrorText is what a delete writes where a reference was: a
/// ref_error hazard holds only while its subject still holds it.
pub(crate) const REF_ERROR_TEXT: &str = "#REF!";

/// RefErrors are the ref_error ids the ops of a plan reported so far, in
/// order, with what drop_overwritten asks of them. A plan may write
/// thousands of cells after a delete that left thousands of ids, so neither
/// is walked, nor parsed, once per op.
#[derive(Default)]
pub(crate) struct RefErrors {
    /// ids are the ids; None is one an op wrote over.
    ids: Vec<Option<String>>,
    /// index finds ids by what they name; None until asked for, and after
    /// ids moved or came.
    index: Option<RefIndex>,
    /// others_hold is otherFormulasHold of a sheet, by its folded name, for
    /// as long as every op only writes cells or names.
    others_hold: HashMap<String, bool>,
}

/// SheetRefs are the places and areas of the ids of one sheet, by the row
/// and column of their first cell.
type SheetRefs = BTreeMap<(i64, i64), Vec<(usize, Area)>>;

/// RefIndex is where RefErrors holds the ids of cells and ranges, by folded
/// sheet and first cell, and of names, by unit_key.
#[derive(Default)]
struct RefIndex {
    cells: HashMap<String, SheetRefs>,
    names: HashMap<String, Vec<usize>>,
}

impl RefIndex {
    /// new indexes ids by their places.
    fn new(ids: &[Option<String>]) -> RefIndex {
        let mut ix = RefIndex::default();
        for (i, id) in ids.iter().enumerate() {
            let Some(Ok(r)) = id.as_deref().map(parse_ref) else {
                continue;
            };
            if r.kind == REF_NAME {
                ix.names
                    .entry(unit_key(REF_NAME, &r.sheet, &r.name))
                    .or_default()
                    .push(i);
            } else if r.kind == REF_RANGE && r.range.kind == RangeKind::Cells {
                let area = r.range.bounds();
                ix.cells
                    .entry(casefold::simple(&r.sheet))
                    .or_default()
                    .entry((area.0, area.1))
                    .or_default()
                    .push((i, area));
            }
        }
        ix
    }

    /// inside returns the places of the ids that lie inside unit u, a range
    /// or a name.
    fn inside(&self, u: &Unit) -> Vec<usize> {
        match u.kind {
            UnitKind::UnitName => {
                let named = parse_ref(&u.id)
                    .ok()
                    .and_then(|n| self.names.get(&unit_key(REF_NAME, &n.sheet, &n.name)));
                named.cloned().unwrap_or_default()
            }
            UnitKind::UnitRange if u.r1 <= u.r2 && u.c1 <= u.c2 => {
                let Some(cells) = self.cells.get(&casefold::simple(&u.sheet)) else {
                    return Vec::new();
                };
                let begin = cells
                    .range((u.r1, u.c1)..=(u.r2, u.c2))
                    .flat_map(|(_, ids)| ids);
                begin
                    .filter(|(_, a)| u.c1 <= a.1 && a.2 <= u.r2 && a.3 <= u.c2)
                    .map(|&(i, _)| i)
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}

impl RefErrors {
    /// extend adds the ids an op reported.
    pub(crate) fn extend(&mut self, ids: Vec<String>) {
        if !ids.is_empty() {
            self.ids.extend(ids.into_iter().map(Some));
            self.index = None;
        }
    }

    /// into_ids returns the ids left, in the order reported.
    pub(crate) fn into_ids(self) -> Vec<String> {
        self.ids.into_iter().flatten().collect()
    }

    /// follow moves the ids through what one op did: dropRemovedIDs and
    /// followIDs.
    pub(crate) fn follow(&mut self, env: &Reported) {
        if env.removed.is_empty()
            && env.shifted.is_empty()
            && env.renamed.is_empty()
            && env.deleted.is_empty()
        {
            return;
        }
        let ids = std::mem::take(self).into_ids();
        self.extend(follow_ids(drop_removed_ids(ids, &env.removed), env));
    }

    /// drop_overwritten drops the ids the op spec just wrote over (ruling
    /// C15): a cell or range that cell.set or range.set wrote whole (a unit
    /// it reported holds it), and a name name.set set. What the op wrote is
    /// the agent's, a #REF! typed into it included, so the shift's hazard
    /// goes; it stays when the sheet's conditional formats, validations or
    /// extension list hold a #REF! (a hazard there has the same id as its
    /// cells and cannot be told apart). Formatting ops and every other op
    /// leave the ids alone; what they emptied is found at the end (keepHeld).
    pub(crate) fn drop_overwritten(
        &mut self,
        spec: &dyn xlsx_ops::Spec,
        env: &Reported,
        ws: &Rc<xlsx_edit::Workspace>,
    ) {
        let spec: &dyn Any = spec;
        if spec.is::<xlsx_ops::CellSet>()
            || spec.is::<xlsx_ops::RangeSet>()
            || spec.is::<xlsx_ops::NameSet>()
        {
            self.drop_inside(&env.changed, |sheet| other_formulas_hold(ws, sheet));
        } else {
            self.others_hold.clear();
        }
    }

    /// drop_inside drops the ids inside units, but for a cell or range on a
    /// sheet others_hold holds of.
    fn drop_inside(&mut self, units: &[Unit], others_hold: impl Fn(&str) -> bool) {
        if self.ids.is_empty() {
            return;
        }
        let index = self.index.get_or_insert_with(|| RefIndex::new(&self.ids));
        for u in units {
            let inside = index.inside(u);
            if inside.is_empty() {
                continue;
            }
            if u.kind == UnitKind::UnitRange
                && *self
                    .others_hold
                    .entry(casefold::simple(&u.sheet))
                    .or_insert_with(|| others_hold(&u.sheet))
            {
                continue;
            }
            for i in inside {
                self.ids[i] = None;
            }
        }
    }
}

/// otherFormulasHold reports whether a formula of sheet name outside its
/// cells (conditional formats, data validations, the extension list's
/// x14 formats and validations) holds a #REF!, or cannot be read: true
/// keeps a hazard on the sheet, which may be one of theirs.
pub(crate) fn other_formulas_hold(ws: &Rc<xlsx_edit::Workspace>, name: &str) -> bool {
    let Ok(s) = ws.sheet(name) else {
        return true;
    };
    ["conditionalFormatting", "dataValidations", "extLst"]
        .into_iter()
        .any(|local| match s.element(local) {
            Ok(xml) => xml.is_some_and(|xml| xml.contains(REF_ERROR_TEXT)),
            Err(_) => true,
        })
}

/// keepHeld returns the ref_error ids of the plan's end state ws whose
/// subject still holds a #REF! (ruling C15: hazards are computed against
/// the output). A name is kept when its formula holds one; a cell or
/// range when one of its cells has a formula that holds one or a shared
/// formula's child (whose text is its master's), or when the sheet's
/// other formulas hold one (otherFormulasHold). Ids of another form, and
/// those on a sheet that cannot be read, are kept: no fact says they
/// went; so are name ids when the names cannot be listed. Each sheet
/// with ids is read once, over the box that holds them.
pub(crate) fn keep_held(ws: &Rc<xlsx_edit::Workspace>, ids: Vec<String>) -> Vec<String> {
    if ids.is_empty() {
        return ids;
    }
    let mut keep = vec![false; ids.len()];
    // The areas on each sheet, by its folded name: the sheet as the first
    // id names it, and each area with the index of its id.
    let mut by_sheet: BTreeMap<String, (String, Vec<(usize, Area)>)> = BTreeMap::new();
    // The names holding a #REF!, read on the first name id; None inside
    // when they cannot be listed: name ids are kept.
    let mut names: Option<Option<HashSet<String>>> = None;
    for (i, id) in ids.iter().enumerate() {
        match parse_ref(id) {
            Ok(r) if r.kind == REF_NAME => {
                let held = names.get_or_insert_with(|| {
                    let all = ws.defined_names().ok()?;
                    Some(
                        all.iter()
                            .filter(|n| n.text.contains(REF_ERROR_TEXT))
                            .map(|n| unit_key(REF_NAME, &n.sheet, &n.name))
                            .collect(),
                    )
                });
                keep[i] = held
                    .as_ref()
                    .is_none_or(|held| held.contains(&unit_key(REF_NAME, &r.sheet, &r.name)));
            }
            Ok(r) if r.kind == REF_RANGE && r.range.kind == RangeKind::Cells => {
                let k = casefold::simple(&r.sheet);
                by_sheet
                    .entry(k)
                    .or_insert_with(|| (r.sheet, Vec::new()))
                    .1
                    .push((i, r.range.bounds()));
            }
            _ => keep[i] = true,
        }
    }
    for (name, areas) in by_sheet.values() {
        let held = held_ref_errors(ws, name, areas);
        for (i, a) in areas {
            keep[*i] = held.as_ref().is_none_or(|held| holds_cell(held, *a));
        }
    }
    let mut keep = keep.into_iter();
    ids.into_iter()
        .filter(|_| keep.next() == Some(true))
        .collect()
}

/// Area is a rectangle of cells: first row, first column, last row, last
/// column.
type Area = (i64, i64, i64, i64);

/// held_ref_errors returns the cells of sheet name (row, column; in
/// row-major order) inside the box of areas that hold a #REF! as
/// keep_held counts it; None when every id on the sheet is kept (it, or
/// what else it holds, cannot be read or holds a #REF!).
fn held_ref_errors(
    ws: &Rc<xlsx_edit::Workspace>,
    name: &str,
    areas: &[(usize, Area)],
) -> Option<Vec<(i64, i64)>> {
    let s = ws.sheet(name).ok()?;
    if other_formulas_hold(ws, name) {
        return None;
    }
    let areas = areas.iter().map(|(_, a)| *a);
    let (r1, c1, r2, c2) =
        areas.reduce(|b, a| (b.0.min(a.0), b.1.min(a.1), b.2.max(a.2), b.3.max(a.3)))?;
    let mut held = Vec::new();
    let read = s.each(r1, c1, r2, c2, &mut |c| {
        let f = &c.raw.f;
        if f.present
            && (f.text.contains(REF_ERROR_TEXT)
                || f.text.is_empty() && f.type_ == xlsx_sheet::FormulaType::Shared)
        {
            held.push((c.row, c.col));
        }
        Ok(())
    });
    drop(s);
    ws.release(name);
    read.ok().map(|()| held)
}

/// holds_cell reports whether a cell of held (in row-major order) lies in
/// area a.
fn holds_cell(held: &[(i64, i64)], (r1, c1, r2, c2): Area) -> bool {
    let from = held.partition_point(|&p| p < (r1, c1));
    held[from..]
        .iter()
        .take_while(|p| p.0 <= r2)
        .any(|p| (c1..=c2).contains(&p.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_formula::{Edit, EditKind};

    fn follow(id: &str, env: &Reported) -> Option<String> {
        follow_ids(vec![id.into()], env).pop()
    }

    #[test]
    fn ids_follow_edits_and_renames() {
        let env = Reported {
            shifted: vec![Edit {
                sheet: "budget".into(),
                kind: EditKind::DeleteRows,
                at: 3,
                count: 2,
            }],
            renamed: vec![["Budget".into(), "Q1 Budget".into()]],
            ..Default::default()
        };
        assert_eq!(follow("Budget!A5", &env).as_deref(), Some("'Q1 Budget'!A3"));
        assert_eq!(
            follow("Budget!A2:B4", &env).as_deref(),
            Some("'Q1 Budget'!A2:B2")
        );
        assert_eq!(follow("Budget!A3:B4", &env), None);
        assert_eq!(follow("Other!A3", &env).as_deref(), Some("Other!A3"));
        assert_eq!(
            follow("Budget!5:7", &env).as_deref(),
            Some("'Q1 Budget'!5:7")
        );
        assert_eq!(
            follow("name:Budget!Local", &env).as_deref(),
            Some("name:'Q1 Budget'!Local")
        );
        assert_eq!(follow("not an id", &env).as_deref(), Some("not an id"));
    }

    #[test]
    fn a_deleted_name_goes() {
        let env = Reported {
            deleted: vec!["name:TAX".into()],
            ..Default::default()
        };
        assert_eq!(follow("name:Tax", &env), None);
        assert_eq!(
            follow("name:Budget!Tax", &env).as_deref(),
            Some("name:Budget!Tax")
        );
    }

    /// left is what of ids is left once units are written over.
    fn left(ids: &[&str], units: &[Unit], others_hold: bool) -> Vec<String> {
        let mut e = RefErrors::default();
        e.extend(ids.iter().map(|id| id.to_string()).collect());
        e.drop_inside(units, |_| others_hold);
        e.into_ids()
    }

    /// range is the unit of a range of sheet Budget.
    fn range(r1: i64, c1: i64, r2: i64, c2: i64) -> Unit {
        Unit {
            kind: UnitKind::UnitRange,
            sheet: "Budget".into(),
            r1,
            c1,
            r2,
            c2,
            ..Unit::default()
        }
    }

    #[test]
    fn a_written_range_covers_ids_inside_it() {
        let ids = [
            "Budget!2:3",
            "budget!A2:B4",
            "Budget!B3",
            "Budget!A2:C4",
            "Other!A2",
            "Budget!B3",
            "Budget!C3",
            "Budget!A5",
            "not an id",
        ];
        let kept = [
            "Budget!2:3",
            "Budget!A2:C4",
            "Other!A2",
            "Budget!C3",
            "Budget!A5",
            "not an id",
        ];
        assert_eq!(left(&ids, &[range(2, 1, 4, 2)], false), kept);
        assert_eq!(left(&ids, &[range(2, 1, 4, 2)], true), ids);
        assert_eq!(
            left(
                &["Budget!A2:B4"],
                &[range(2, 1, 3, 2), range(4, 1, 4, 2)],
                false
            ),
            ["Budget!A2:B4"],
            "no one unit holds it"
        );
    }

    #[test]
    fn a_written_name_is_dropped() {
        let name = Unit {
            kind: UnitKind::UnitName,
            id: "name:TAX".into(),
            ..Unit::default()
        };
        assert_eq!(
            left(&["name:Tax", "name:Budget!Tax", "Budget!A1"], &[name], true),
            ["name:Budget!Tax", "Budget!A1"]
        );
    }

    #[test]
    fn ids_are_found_after_they_move_and_come() {
        let mut e = RefErrors::default();
        e.extend(vec!["Budget!A5".into(), "Budget!A9".into()]);
        e.drop_inside(&[range(1, 1, 1, 1)], |_| false);
        let insert = Edit {
            sheet: "Budget".into(),
            kind: EditKind::InsertRows,
            at: 1,
            count: 1,
        };
        e.follow(&Reported {
            shifted: vec![insert],
            ..Default::default()
        });
        e.extend(vec!["Budget!B1".into()]);
        e.drop_inside(&[range(6, 1, 6, 1), range(1, 2, 1, 2)], |_| false);
        assert_eq!(e.into_ids(), ["Budget!A10"]);
    }

    #[test]
    fn cells_are_found_in_an_area() {
        let held = [(1, 5), (3, 2), (3, 9), (7, 1)];
        assert!(holds_cell(&held, (3, 9, 3, 9)));
        assert!(holds_cell(&held, (2, 1, 5, 2)));
        assert!(holds_cell(&held, (1, 1, 7, 1)));
        assert!(!holds_cell(&held, (1, 6, 2, 9)));
        assert!(!holds_cell(&held, (3, 3, 6, 8)));
        assert!(!holds_cell(&[], (1, 1, 9, 9)));
    }
}
