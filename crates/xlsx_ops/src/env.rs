use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Env is what an operation runs against: the plan's working copy and
/// what the operation reports back for the result.
#[derive(Clone)]
pub struct Env {
    /// WS is the plan's working copy.
    pub ws: Option<Rc<xlsx_edit::Workspace>>,
    /// Index is the operation's position in the plan.
    pub index: i64,
    /// IDs is the transaction's source of fresh GUIDs (plan.Tx.IDs); nil
    /// means ids.Default(). Operations use nothing else for new ids.
    pub ids: Rc<dyn ids::Source>,
    /// Created is the address of what the operation created that its `as`
    /// names (sheet.add: "sheet:New").
    pub created: RefCell<String>,
    /// Changed are the result's changed units, in the order reported;
    /// Deleted the addresses that no longer exist (rows "Budget!5:7",
    /// columns "Budget!C:E", names "name:Tax"); RefErrors the cells or
    /// names a delete turned into #REF! (the ref-error hazard).
    pub changed: RefCell<Vec<Unit>>,
    pub deleted: RefCell<Vec<String>>,
    pub ref_errors: RefCell<Vec<String>>,
    /// Shifted are the structural edits the op made (row and column
    /// inserts and deletes) and Renamed the sheet renames ([old, new]),
    /// in order: apply rebases the units earlier ops reported, and the
    /// aliases, so that every id in the result is a final address.
    pub shifted: RefCell<Vec<xlsx_formula::Edit>>,
    pub renamed: RefCell<Vec<[String; 2]>>,
    /// Removed are the sheets the op deleted, by name: apply drops the
    /// units earlier ops reported on them.
    pub removed: RefCell<Vec<String>>,
    /// Copied is the part the op added as a copy and the part it copied,
    /// by part name ([copy, source]; sheet.duplicate): the commit gate
    /// lets the copy hold its source's own defects (integrity.Scope.Copies).
    pub copied: RefCell<[String; 2]>,
}

/// UnitKind is the kind of a changed unit.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum UnitKind {
    #[default]
    UnitRange = 0,
    UnitSheet = 1,
    UnitName = 2,
    UnitTable = 3,
}

/// Unit is one changed unit.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Unit {
    pub kind: UnitKind,
    /// ID is its address.
    pub id: String,
    /// Sheet and the bounds are a UnitRange's (to read it back).
    pub sheet: String,
    pub r1: i64,
    pub c1: i64,
    pub r2: i64,
    pub c2: i64,
    /// FormulasAdjusted is a UnitSheet's count of rewritten formulas.
    pub formulas_adjusted: i64,
    /// Link is set on a UnitRange reported only because a hyperlink's
    /// location in it changed (ChangedLink): a later op may change it
    /// back (a sheet renamed there and back), so apply lists it only
    /// when read shows it differently from the input.
    pub link: bool,
}

impl Env {
    /// ChangedRange reports rows r1..r2, columns c1..c2 of sheet as changed.
    pub fn changed_range(&self, sheet: &str, r1: i64, c1: i64, r2: i64, c2: i64) {
        todo!()
    }

    /// ChangedLink reports rows r1..r2, columns c1..c2 of sheet, the range
    /// of a hyperlink whose location the op rewrote, as changed (Unit.Link).
    pub fn changed_link(&self, sheet: &str, r1: i64, c1: i64, r2: i64, c2: i64) {
        todo!()
    }

    /// ChangedSheet reports sheet as restructured or adjusted.
    pub fn changed_sheet(&self, sheet: &str, adjusted: i64) {
        todo!()
    }

    /// ChangedName reports a defined name (its address) as changed.
    pub fn changed_name(&self, id: &str) {
        todo!()
    }

    /// ChangedTable reports table name on sheet as changed (added).
    pub fn changed_table(&self, sheet: &str, name: &str) {
        todo!()
    }

    /// Sheet opens the sheet named name for the operation, mapping the edit
    /// layer's errors onto the contract's: not_found and unreadable_target
    /// at field.
    pub fn sheet(&self, name: &str, field: &str) -> std::result::Result<Rc<xlsx_edit::Sheet>, gostd::Error> {
        todo!()
    }
}

/// Rejection is an operation refusing the document: a contract error
/// code (not_found, ambiguous, unreadable_target, operation_failed), the
/// field at fault ("" for the operation), the message, and the detail
/// the contract asks for (unreadable_target: what is wrong;
/// operation_failed for a refused construct: the construct).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rejection {
    pub code: String,
    pub field: String,
    pub msg: String,
    pub detail: String,
    /// Matches is an ambiguous selection's count.
    pub matches: i64,
}

impl gostd::ErrorValue for Rejection {
    fn message(&self) -> String {
        todo!()
    }
}

/// Refuse returns a Rejection with code, field and a formatted message.
pub fn refuse(code: &str, field: &str, msg: impl Into<String>) -> Rejection {
    todo!()
}

/// FromEdit maps an error of the edit layer onto a Rejection at field:
/// edit.ErrNotFound is not_found, *edit.Unreadable unreadable_target with
/// its detail, and a content types stream no part can be registered in
/// (*opc.ContentTypesError) unreadable_target with what is wrong with it;
/// a Rejection passes; anything else is returned as it is (a
/// bug or an I/O failure: internal).
pub fn from_edit(err: Option<&gostd::Error>, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// AgentText is an edit-layer message as an agent sees it: without the
/// layer's "edit: " prefixes, which name the package that failed, not
/// what is wrong.
pub fn agent_text(s: &str) -> String {
    todo!()
}
