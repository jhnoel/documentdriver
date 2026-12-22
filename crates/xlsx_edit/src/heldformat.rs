use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// dropHeld returns f without the fields that cellXfs entry xf already
/// has, as read --detail styles shows them (cellfmt.Of): a colour that
/// matches (case aside), a number format, alignment or border that is
/// the same, and a default (false, general, bottom, General, none) where
/// read shows none and has no reason to leave a field out. held is true
/// when nothing is left: the cell keeps its style index. Writing what
/// read shows is then a no-op, however the part spells the elements.
pub(crate) fn drop_held(t: &xlsx_cellfmt::Lists, xf: i64, f: &mut CellFormat) -> (CellFormat, bool) {
    todo!()
}

impl Styles {
    /// Holds reports whether cellXfs entry xf already has every field of f,
    /// as read --detail styles shows it, so that WithFormat gives xf back
    /// with nothing added; it changes nothing. An entry that exists holds
    /// even when it could not be the base of a new entry (checkBase): a
    /// format equal to what read shows needs no new entry, so a defect
    /// elsewhere in the styles part does not block it (contract §10). An
    /// entry that does not exist, or a value WithFormat refuses, does not
    /// hold: the caller writes as it would have and WithFormat reports the
    /// fault there.
    pub fn holds(&self, xf: i64, f: &CellFormat) -> bool {
        todo!()
    }

    /// Shown returns cellXfs entry xf's format as read --detail styles shows
    /// it (cellfmt.Of) and the reasons for each field it leaves out.
    pub fn shown(&self, xf: i64) -> (xlsx_cellfmt::Format, Vec<String>) {
        todo!()
    }
}
