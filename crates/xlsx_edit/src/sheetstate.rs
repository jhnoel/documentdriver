use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// sheetEntry returns the workbook's index-th <sheet> element (tab
    /// order) through the workbook handle.
    pub(crate) fn sheet_entry(&self, index: i64) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// SetSheetState sets the index-th sheet's sheet@state to state as
    /// stored ("hidden", "veryHidden"), or removes the attribute for
    /// "visible" (its default, as Excel writes a visible sheet), then
    /// ReloadBook. A sheet already in that state is left alone. The caller
    /// keeps one sheet visible.
    pub fn set_sheet_state(&self, index: i64, state: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// ActiveTabs returns each bookViews/workbookView's activeTab, in
    /// document order (0, the schema default, when absent or not an index);
    /// a workbook with no bookViews has one view, on sheet 0.
    pub fn active_tabs(&self) -> std::result::Result<Vec<i64>, gostd::Error> {
        todo!()
    }

    /// SetActiveTab sets the view-th workbookView's activeTab to tab, or
    /// removes the attribute for 0, its default, as Excel writes it. A
    /// workbook with no bookViews gets <bookViews><workbookView/> for a tab
    /// other than 0 (ensureBookView).
    pub fn set_active_tab(&self, view: i64, tab: i64) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// ensureBookView returns the workbook's bookViews, first adding
    /// <bookViews><workbookView/></bookViews> where the schema puts it when
    /// there is none (every workbookView attribute is optional).
    pub(crate) fn ensure_book_view(&self) -> std::result::Result<Option<Node>, gostd::Error> {
        todo!()
    }
}
