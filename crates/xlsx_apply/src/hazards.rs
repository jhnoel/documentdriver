use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// followIDs returns the ref-error ids earlier ops reported, moved
/// through what one op did (env): its structural edits, its sheet
/// renames and the names it deleted. A cell or range on a sheet an edit
/// shifts moves as a changed range does (shiftUnit: a range a delete
/// cuts shrinks, one it removes whole goes); a renamed sheet's cells,
/// ranges and scoped names take the new name; a name the op deleted
/// goes. Ids on a sheet the op deleted are dropRemovedIDs'.
pub(crate) fn follow_ids(ids: &[String], env: &xlsx_ops::Env) -> Vec<String> {
    todo!()
}

/// followID is followIDs for one id; false when the op removed what it
/// names. An id that does not parse, or that nothing the op did reaches,
/// is returned as it is.
pub(crate) fn follow_id(id: &str, env: &xlsx_ops::Env, gone: &std::collections::BTreeMap<String, bool>) -> Option<String> {
    todo!()
}

impl Origins {
    /// goneSheets returns the names (as they were when deleted) of the
    /// sheets one op deleted that the input had: a reference to one of them
    /// that the plan leaves, while no sheet of the output takes its name, is
    /// a dangling-link (ruling C10). A sheet the plan made is left out (a
    /// location naming it named a sheet the input lacked).
    pub(crate) fn gone_sheets(&self, removed: &[String]) -> Vec<String> {
        todo!()
    }
}

/// danglingHazards returns the dangling-link hazards of the plan's end
/// state ws (ruling C10): the references ops.DanglingLinks finds to the
/// sheets in gone that no sheet of ws is called, each once (by id and
/// detail), new.
pub(crate) fn dangling_hazards(ws: &Rc<xlsx_edit::Workspace>, gone: &[String]) -> Vec<plan::Hazard> {
    todo!()
}

/// refErrorText is what a delete writes where a reference was: a
/// ref-error hazard holds only while its subject still holds it.
pub(crate) const REF_ERROR_TEXT: &str = "#REF!";

/// dropOverwritten returns the ref-error ids earlier ops reported without
/// those the op spec just wrote over (ruling C15): a cell or range that
/// cell.set or range.set wrote whole (a unit it reported holds it), and a
/// name name.set set. What the op wrote is the agent's, a #REF! typed
/// into it included, so the shift's hazard goes; it stays when the
/// sheet's conditional formats, validations or extension list hold a
/// #REF! (a hazard there has the same id as its cells and cannot be told
/// apart). Formatting ops and every other op leave the ids alone; what
/// they emptied is found at the end (keepHeld).
pub(crate) fn drop_overwritten(ids: &[String], spec: &dyn xlsx_ops::Spec, env: &xlsx_ops::Env) -> Vec<String> {
    todo!()
}

/// overwritten reports whether the op of env wrote over all of id: a
/// name it reported, or a cell or range inside a range unit it reported
/// on the same sheet whose other formulas hold no #REF! (otherFormulasHold).
pub(crate) fn overwritten(id: &str, env: &xlsx_ops::Env) -> bool {
    todo!()
}

/// otherFormulasHold reports whether a formula of sheet name outside its
/// cells (conditional formats, data validations, the extension list's
/// x14 formats and validations) holds a #REF!, or cannot be read: true
/// keeps a hazard on the sheet, which may be one of theirs.
pub(crate) fn other_formulas_hold(ws: &Rc<xlsx_edit::Workspace>, name: &str) -> bool {
    todo!()
}

/// keepHeld returns the ref-error ids of the plan's end state ws whose
/// subject still holds a #REF! (ruling C15: hazards are computed against
/// the output). A name is kept when its formula holds one; a cell or
/// range when one of its cells has a formula that holds one or a shared
/// formula's child (whose text is its master's), or when the sheet's
/// other formulas hold one (otherFormulasHold). Ids of another form, and
/// those on a sheet that cannot be read, are kept: no fact says they
/// went; so are name ids when the names cannot be listed. Each sheet with ids is read once, over the box that holds them.
pub(crate) fn keep_held(ws: &Rc<xlsx_edit::Workspace>, ids: &[String]) -> Vec<String> {
    todo!()
}
