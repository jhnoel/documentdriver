use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// MoveSheet moves the from-th sheet entry (tab order) to just before
    /// (after false) or after (after true) the to-th, then ReloadBook. What
    /// names a sheet by tab index follows it: every definedName@localSheetId
    /// and each workbookView's activeTab (0 when absent, so moving the first
    /// sheet writes it, and a move to 0 removes it, as Excel writes 0); a value that names no sheet is left as it is.
    /// workbookView@firstSheet is where the tab bar is scrolled, not a
    /// sheet, and stays. It returns the new position of every old
    /// index. Moving a sheet next to itself, or to where it already is,
    /// changes nothing.
    pub fn move_sheet(&self, from: i64, to: i64, after: bool) -> std::result::Result<Vec<i64>, gostd::Error> {
        todo!()
    }
}
