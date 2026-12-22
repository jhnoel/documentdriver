use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CellAt is a table cell's place in its table: Row and Col count from 1,
/// and since a row holds one cell per grid column, Col is the grid
/// column. The zero CellAt names the object itself.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellAt {
    pub row: i64,
    pub col: i64,
}

impl CellAt {
    /// IsZero reports whether c names no cell.
    pub fn is_zero(self) -> bool {
        todo!()
    }
}

/// cellSuffix splits a cell address, slide3/s17/row:2/cell:1 (or
/// $name/row:2/cell:1), into the object's address and the cell. An
/// address without /row: is the object's, with the zero CellAt. A
/// malformed suffix is an error.
pub(crate) fn cell_suffix(at: &str) -> std::result::Result<(String, CellAt), gostd::Error> {
    todo!()
}

/// positive parses a decimal integer of at least 1, digits only, with no
/// leading zero (the form read shows; docx addresses refuse one too).
pub(crate) fn positive(s: &str) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

impl Tx {
    /// textTarget resolves the target of a text operation: the object at id
    /// on slide, or with a cell its table's cell (cellTarget).
    pub(crate) fn text_target(&self, slide: &str, id: &str, cell: CellAt) -> std::result::Result<Rc<pptx_ops_edit::Handle>, gostd::Error> {
        todo!()
    }
}

/// holdsText fails unless the object may hold text: a shape (p:sp) does;
/// a connector, picture or group has no text body in the schema.
pub(crate) fn holds_text(h: &pptx_ops_edit::Handle) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Tx {
    /// cellTarget resolves the cell of the table frame at id on slide and
    /// declares the frame as the operation's target (edit.Workspace.TableCell).
    /// A table frame is otherwise read-only; its cells' text bodies are the
    /// part a text operation writes. A table whose grid cannot be read is
    /// refused as unreadable (prop.ErrNotDerived, unreadable_target); a
    /// merged-away cell or one without a text body is refused.
    pub(crate) fn cell_target(&self, slide: &str, id: &str, cell: CellAt) -> std::result::Result<Rc<pptx_ops_edit::Handle>, gostd::Error> {
        todo!()
    }
}
