use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// rebase moves the units earlier ops reported, and the aliases, through
/// one op's structural edits and sheet renames, in order. A range on the
/// edited sheet moves as the edit moves its rows or columns and shrinks
/// where a delete cuts it; one a delete removes whole is dropped (its
/// cells no longer exist). A rename renames the sheet in every range,
/// sheet and sheet-scoped name unit and in every alias.
pub(crate) fn rebase(res: &mut ApplyResult, shifted: &[xlsx_formula::Edit], renamed: &[[String; 2]]) {
    todo!()
}

/// shiftUnit moves range unit u through e; false when e deletes it whole.
pub(crate) fn shift_unit(u: &mut xlsx_ops::Unit, e: &xlsx_formula::Edit) -> (xlsx_ops::Unit, bool) {
    todo!()
}

/// renameNameID renames the scope sheet of a name unit's id
/// ("name:Old!Local"). The id is parsed with model.ParseRef, which
/// splits at the last "!" outside quotes, and rebuilt with
/// model.NameID, which quotes the new sheet as a reference prefix
/// writes it; an id ParseRef refuses, or one scoped to another sheet,
/// is returned unchanged.
pub(crate) fn rename_name_id(id: &str, old: &str, name: &str) -> String {
    todo!()
}

/// dropRemoved drops what earlier ops reported on the sheets one op
/// deleted: range and sheet units on them, units of names scoped to
/// them (deleted with the sheet), and aliases naming them, so that every
/// id in the result still exists.
pub(crate) fn drop_removed(res: &mut ApplyResult, removed: &[String]) {
    todo!()
}

/// dropRemovedIDs returns ids without those on a sheet in removed: a
/// cell, range or sheet on it, or a name scoped to it. A hazard an
/// earlier op reported there names something that no longer exists.
pub(crate) fn drop_removed_ids(ids: &[String], removed: &[String]) -> Vec<String> {
    todo!()
}
