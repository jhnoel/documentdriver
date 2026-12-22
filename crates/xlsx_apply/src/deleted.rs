use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// origins maps what a plan's ops see back to the input workbook, so
/// that the result's deleted lists only what the input had, under the
/// input's addresses (docs/contract.md §4): a sheet by its input name, a
/// name by its input id, rows and columns by their input numbers. A
/// sheet, name, table, row or column an earlier op of the plan made is
/// left out when a later op deletes it.
///
/// It needs nothing but what each op reports (ops.Env): sheet.add's
/// Created, name.add's changed names, table.add's changed tables, the
/// structural edits (Shifted) and the renames, in plan order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Origins {
    /// sheets maps a sheet's folded current name to its input name, or
    /// to "" for a sheet the plan made. A sheet that is not in it has
    /// its input name.
    pub(crate) sheets: std::collections::BTreeMap<String, String>,
    /// newNames are the folded ids of the defined names the plan made.
    pub(crate) new_names: std::collections::BTreeMap<String, bool>,
    /// newTables are the folded names of the tables the plan made
    /// (table names are workbook-wide and do not follow sheet renames).
    pub(crate) new_tables: std::collections::BTreeMap<String, bool>,
    /// edits are the structural edits made so far on each input sheet
    /// (by folded input name), each in the frame it was made in.
    pub(crate) edits: std::collections::BTreeMap<String, Vec<xlsx_formula::Edit>>,
}

/// newOrigins returns the tracker of a plan that has not run an op yet.
pub(crate) fn new_origins() -> Origins {
    todo!()
}

impl Origins {
    /// sheet returns the input name of the sheet now called name, and false
    /// when the plan made it.
    pub(crate) fn sheet(&self, name: &str) -> Option<String> {
        todo!()
    }

    /// sheetTables returns the tables on the sheet now called name that the
    /// plan did not make, in read's order (the sheet's relationships), as
    /// table addresses: what goes with the sheet when sheet.delete deletes
    /// it, taken before it runs. A sheet whose tables cannot be listed has
    /// none here: sheet.delete lists them with the same call and refuses on
    /// its error, so no result is built from such a sheet.
    pub(crate) fn sheet_tables(&self, ws: &xlsx_edit::Workspace, name: &str) -> Vec<String> {
        todo!()
    }

    /// step takes what op name reported in env and returns its deleted
    /// addresses as the input had them (none for what the plan made), then
    /// records what the op made, its structural edits and its renames for
    /// the ops after it. tables are the input tables on a sheet the op
    /// deletes (sheetTables, taken before it ran): they follow the sheet's
    /// address, before its names. A sheet the op renamed lists its input
    /// address and those of its scoped names, in read's order (ruling C14):
    /// they no longer resolve unless a later op makes them again
    /// (outputLacks).
    pub(crate) fn step(&mut self, name: &str, env: &xlsx_ops::Env, tables: &[String]) -> std::result::Result<Vec<String>, gostd::Error> {
        todo!()
    }
}

/// outputLacks returns deleted without the sheet, table and name
/// addresses that resolve in ws at the end of the plan (R1: deleted is
/// what resolved in the input and does not in the output; an address
/// deleted and made again is not listed). Rows and columns are
/// positions, not names, and stay as origins mapped them. Each address
/// is listed once already (origins drops a delete of what the plan made
/// again; a rename and a later delete of the same sheet both list it,
/// and the later entry is kept). The end state is read only for the
/// kinds deleted holds. Addresses are compared by unitKey, as the
/// workspace resolves them, ignoring case (ruling C20): a sheet renamed
/// in case only, or renamed and made again under its old name in another
/// case, still resolves and is not listed.
///
/// remade are the unitKeys of the addresses it leaves out: made again
/// after their delete, they are in changed only if they read differently
/// (dropUnread).
pub(crate) fn output_lacks(ws: &xlsx_edit::Workspace, deleted: &[String]) -> std::result::Result<(Vec<String>, std::collections::BTreeMap<String, bool>), gostd::Error> {
    todo!()
}

/// unitKey is the key outputLacks compares a sheet, table or name by:
/// its kind and the simple case folds of its sheet and name (a sheet's
/// name is its sheet; a table has no sheet; a name's sheet is "" for
/// workbook scope), so quoting and case do not tell two spellings apart.
/// It is the one test of "the same address" in the result lists (ruling
/// C20): two keys are equal exactly when the workspace's lookups
/// (edit.Workspace.SheetRef, its name lookup, table.delete's) take one
/// spelling for the other, since casefold.Simple folds are equal exactly
/// when strings.EqualFold, their comparison, is.
pub(crate) fn unit_key(kind: xlsx_model::RefKind, sheet: &str, name: &str) -> String {
    todo!()
}

/// newNameKey is the key of the defined name ref in origins.newNames: its
/// id, folded.
pub(crate) fn new_name_key(ref_: &xlsx_model::Ref) -> String {
    todo!()
}

impl Origins {
    /// inputLines returns the rows or columns delete e removed, as the input
    /// numbered them: e's lines mapped back through the edits made before
    /// it on its sheet, without those an earlier insert made. They may come
    /// out as several runs (lines an earlier delete took lie between them).
    /// A sheet the plan made has none.
    pub(crate) fn input_lines(&self, e: &xlsx_formula::Edit) -> Vec<String> {
        todo!()
    }
}

/// undo maps runs of lines (first, last; 1-based, ascending, disjoint)
/// from the frame after edit p to the frame before it: an insert's lines
/// go (they were not there before it) and the lines after them move
/// back; after a delete, the lines from its index on move forward past
/// what it took, which splits a run across it.
pub(crate) fn undo(runs: &[[i64; 2]], p: &xlsx_formula::Edit) -> Vec<[i64; 2]> {
    todo!()
}

impl Origins {
    /// renamedAway returns the input addresses a rename of the sheet old to
    /// now took away: the sheet's (in, its input name) and those of the
    /// names scoped to it that the plan did not make, in read's order, under
    /// the input name. outputLacks drops those that still resolve (a
    /// case-only rename, ruling C20).
    pub(crate) fn renamed_away(&self, ws: &xlsx_edit::Workspace, in_: &str, old: &str, now: &str) -> std::result::Result<Vec<String>, gostd::Error> {
        todo!()
    }
}

/// lastOnce returns addresses with each listed once, at its last place:
/// a sheet renamed and then deleted is listed by both ops, and the
/// delete's entry (the sheet, then its tables and names) is kept.
pub(crate) fn last_once(addresses: &[String]) -> Vec<String> {
    todo!()
}
