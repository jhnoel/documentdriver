use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// FilterDatabase is the built-in defined name Excel keeps beside a
/// sheet's filter, scoped to the sheet and hidden: its text is the
/// filter's range ('Sheet 1'!$A$1:$C$10).
pub const FILTER_DATABASE: &str = "_xlnm._FilterDatabase";

impl Workspace {
    /// SetFilterDatabase makes the FilterDatabase names scoped to sheet (by
    /// name, ignoring case) hold text: each one's stored formula is
    /// replaced (its other attributes kept), or, when the sheet has none,
    /// one is added as Excel writes it (name, localSheetId, hidden="1"),
    /// after the last name. It reports whether anything changed; a sheet the
    /// workbook does not have is ErrNotFound.
    pub fn set_filter_database(&self, sheet: &str, text: &str) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}
