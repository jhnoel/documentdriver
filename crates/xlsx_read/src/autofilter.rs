use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Book {
    /// autoFilter returns the sheet's filter (the autoFilter element at the
    /// Index's span of text) when its range meets rows r1..r2, columns
    /// c1..c2, or nil. What the entry cannot show (sheet.ShowAutoFilter's
    /// reasons) is a NoteAutoFilter note each; a sheet with more than one
    /// autoFilter element, one that cannot be read, or one whose range does
    /// not parse is left out with a note.
    pub(crate) fn auto_filter(&self, sh: &SheetInfo, text: &str, ix: &xlsx_sheet::Index, r1: i64, c1: i64, r2: i64, c2: i64) -> Option<AutoFilterEntry> {
        todo!()
    }
}
