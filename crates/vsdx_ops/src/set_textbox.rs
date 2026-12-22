use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// The control handle row Visio's Dynamic connector moves its text
/// with: section Control (as Visio stores it and the schema names it,
/// Control_Type), row TextPosition, which formulas name
/// Controls.TextPosition.
pub(crate) const CONTROL_SECTION: &str = "Control";

pub(crate) const TEXT_POSITION_ROW: &str = "TextPosition";

/// textBoxWrite is what a text_block box or angle writes: shape-level
/// cells, and the Controls.TextPosition row cells when the shape's text
/// pin follows that control handle.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextBoxWrite {
    pub(crate) cells: Vec<vsdx_edit::EditCell>,
    pub(crate) control: Vec<vsdx_edit::EditCell>,
}

/// textBoxCells builds the writes that put the text block of st (the
/// shape at addr, address a) at tb.Box and tb.Angle (the plan's units
/// scaled by scale; a member left out keeps its value), through
/// place.TextCellsFor: the block pinned at its centre. Nothing is
/// written when the box and angle read shows already equal the wanted
/// ones (in read's rounding), whatever their size; a different box
/// whose width or height is not positive is invalid_operation at
/// text_block.box. Each cell is written in Visio's form: a
/// plain value, TxtLocPinX and TxtLocPinY with Visio's TxtWidth*0.5 and
/// TxtHeight*0.5 formulas, and, on a shape whose TxtPinX and TxtPinY
/// follow Controls.TextPosition (the Dynamic connector), the control's
/// X and Y, with the pins and the control's XDyn and YDyn as
/// inherited caches (F="Inh"), as Visio stores a connector whose text
/// was moved. A cell bound to another formula refuses (the Formulas
/// rule, operation_failed at text_block).
pub(crate) fn text_box_cells(ws: &vsdx_edit::Workspace, st: &StyleShape, a: &vsdx_vsd::Address, addr: &str, tb: &TextBlockSpec, scale: f64) -> std::result::Result<TextBoxWrite, gostd::Error> {
    todo!()
}

/// currentTextCells returns st's effective text transform cells, a cell
/// no sheet stores taking Visio's default (place.DefaultText), as read
/// derives them.
pub(crate) fn current_text_cells(st: &StyleShape, t: &vsdx_place::Transform) -> vsdx_place::TextCells {
    todo!()
}

/// textCellFormula returns the formula that governs cell name of st and
/// where the cell is stored: the shape's own formula, or for a cell the
/// shape stores only as an inherited cache (F="Inh") or does not store,
/// the formula of its master or style.
pub(crate) fn text_cell_formula(st: &StyleShape, name: &str) -> (String, vsdx_inherit::Origin) {
    todo!()
}

/// followsTextPosition reports whether formula f sets a text pin from
/// the Controls.TextPosition handle (the Dynamic connector's
/// SETATREF(Controls.TextPosition) and SETATREF(Controls.TextPosition.Y)).
pub(crate) fn follows_text_position(f: &str) -> bool {
    todo!()
}
