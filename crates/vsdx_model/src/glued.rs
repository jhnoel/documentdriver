use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// gluedOf handles one Connect row whose FromCell is not BeginX or EndX
/// (a control handle such as Controls.Row_1, 48 in the corpus): it adds
/// a Glued entry to the from-shape's object (read only) and a
/// dangling-glue hazard when ToSheet names no shape. It reports false for
/// an end Connect (BeginX, EndX), which linkConnects handles. Chunk M4b.
pub(crate) fn glued_of(p: Option<&Page>, c: impl Into<Option<Node>>, by_id: &std::collections::BTreeMap<u32, Rc<Placed>>) -> bool {
    todo!()
}

/// connectRow is the attributes of one Connect element that the glue
/// passes read: FromSheet (fromOK when it parses), ToSheet, FromCell and
/// ToCell.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ConnectRow {
    pub(crate) from_id: u32,
    pub(crate) to_id: u32,
    pub(crate) from_ok: bool,
    pub(crate) from_cell: String,
    pub(crate) to_cell: String,
}

/// readConnect reads the attributes of Connect element c.
pub(crate) fn read_connect(c: Node) -> ConnectRow {
    todo!()
}

/// noShapeNote is the note of a Connect whose FromSheet names no shape
/// on the page.
pub(crate) fn no_shape_note(p: &Page) -> vsdx_doc::Note {
    todo!()
}

/// connectNotes adds to p, in document order, the notes linkConnects
/// and gluedOf give for the Connect rows of connects (nil when none)
/// without building any glue: a row with a FromCell whose FromSheet does
/// not parse, is 0, or names a shape for which has reports false gets
/// "connect from sheet names no shape". It is the notes pass of a walk
/// that keeps no placed map (VisitPage, chunk RM2); has reports whether
/// the walk built an object for a stored shape ID.
pub(crate) fn connect_notes(p: Option<&Page>, connects: impl Into<Option<Node>>, has: &mut dyn FnMut(u32) -> bool) {
    todo!()
}
