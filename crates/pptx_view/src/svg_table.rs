use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Svgw {
    /// nums shows lengths in the selected units, separated by spaces.
    pub(crate) fn nums(&self, v: &[f64]) -> String {
        todo!()
    }
}

/// edges returns the len(sizes)+1 grid lines of consecutive sizes from
/// start.
pub(crate) fn edges(start: f64, sizes: &[f64]) -> Vec<f64> {
    todo!()
}

impl Svgw {
    /// tableCells draws a table's cells: a g per row, holding a foreignObject
    /// per grid column under the cell's address, with the JSON view's values:
    /// the cell's html as its content (nothing for a cell without a text
    /// body), data-column-span and data-row-span when above 1, and
    /// data-merged on a cell another cell's span covers. A cell is placed on
    /// the grid from the top left of the box b when the box and the grid's
    /// sizes are read; b is nil for none.
    pub(crate) fn table_cells(&mut self, ob: &pptx_model::Object, b: Option<&geom::GeomBox>) {
        todo!()
    }
}
