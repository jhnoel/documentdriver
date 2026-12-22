use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// deletedCellEquations returns the addresses of the equations, as the
/// input pre shows them (slide3/s17/row:2/cell:1/equation:1), of the
/// table cells the plan's row and column deletes removed from table o of
/// pre, in the input's row then cell order. A cell goes exactly when its
/// row or its column does (ops.Tx.DeletedLines); its equations go with
/// it, while those of cells a delete only moved are followed, not listed.
pub(crate) fn deleted_cell_equations(tx: &pptx_ops::Tx, pre: &pptx_model::Slide, o: &pptx_model::Object) -> std::result::Result<Vec<String>, gostd::Error> {
    todo!()
}
