use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// fillCells returns the cells a fill that is not "none" stores
/// (docs/contract.md §3, Pattern fills), in Visio's order: FillForegnd
/// hex, then FillBkgnd hex with FillBkgndTrans 0 or, for a clear
/// background, FillBkgndTrans 1, then FillPattern (1 for a solid fill,
/// the pattern number otherwise). A solid fill writes no background.
pub(crate) fn fill_cells(f: &PaintSpec, hex: &str) -> Vec<vsdx_edit::EditCell> {
    todo!()
}

/// styleFillMatches reports whether st already shows the fill f with
/// colour hex, as read shows it: the same foreground; for a solid f a
/// FillPattern read shows as solid (1, or none stored; read leaves a
/// gradient out, so a solid fill on one is a change, ruling D10);
/// for a pattern the same FillPattern and the same background (clear
/// when the effective FillBkgndTrans is at least 1, else the
/// effective FillBkgnd with no transparency).
pub(crate) fn style_fill_matches(st: &StyleShape, f: &PaintSpec, hex: &str) -> bool {
    todo!()
}
