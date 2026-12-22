use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// HyperlinkRow is one Hyperlink row to write: its row name and the
/// stored V of each cell of vsd.HyperlinkCells, in that order (the
/// booleans as "0" or "1").
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HyperlinkRow {
    pub name: String,
    pub v: [String; 9],
}

impl Workspace {
    /// SetHyperlinks replaces the Hyperlink section of the shape at shape
    /// with rows: the shape's own section (whatever it holds, a Del
    /// section included) is replaced by one holding rows in order, each
    /// row with every cell of vsd.HyperlinkCells, or removed when rows is
    /// empty; a shape with no section gets one in schema order. It writes
    /// only the shape's own sheet: the caller refuses a shape whose master
    /// stores Hyperlink rows. A missing shape is an ErrNotFound error.
    pub fn set_hyperlinks(&self, shape: &str, rows: &[HyperlinkRow]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// hyperlinkSectionFragment returns the Hyperlink Section holding rows
/// as XML, each Row named by its name with one Cell per entry of
/// vsd.HyperlinkCells.
pub(crate) fn hyperlink_section_fragment(rows: &[HyperlinkRow]) -> Vec<u8> {
    todo!()
}
