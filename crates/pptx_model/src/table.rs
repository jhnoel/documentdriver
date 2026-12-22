use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Reader {
    /// table reads a table frame's grid through derive.ReadTable, the read
    /// half the cell writes share: column widths, row heights and each cell's
    /// text body in the text grammar (the reader shapes use), with its spans
    /// and merge flags. A part that cannot be read is left out with a note;
    /// a table without an a:tbl shows no grid at all.
    pub(crate) fn table(self: &Rc<Self>, o: &Rc<Object>, frame: impl Into<Option<Node>>) {
        todo!()
    }
}

/// emus converts stored EMU values to the model's floats.
pub(crate) fn emus(v: &[pptx_derive::EMU]) -> Vec<f64> {
    todo!()
}
