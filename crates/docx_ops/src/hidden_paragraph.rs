use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// hiddenParagraph refuses paragraph p, addressed as id, when read's
/// markup does not show it: it lies in a vertically merged continuation
/// cell that read folds into the rowspan of the cell above
/// (view.Visibility, the rule read and find use). An address read does
/// not show is not_found, as one no paragraph holds is (R3).
pub(crate) fn hidden_paragraph(p: Node, id: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
