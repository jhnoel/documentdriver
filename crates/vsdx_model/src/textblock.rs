use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// textBlockMargins are the margin cells in TextBlockInfo.Margins order.
pub(crate) static TEXT_BLOCK_MARGINS: [&'static str; 4] = ["LeftMargin", "TopMargin", "RightMargin", "BottomMargin"];

/// textBlockCells reads one object's text block cells: the effective
/// cell of name, with Local set when the shape or its master stores it
/// and best the most inherited origin read so far.
#[derive(Clone)]
pub(crate) struct TextBlockCells {
    pub(crate) r: Rc<vsdx_inherit::Resolver>,
    pub(crate) s: Rc<vsdx_inherit::Shape>,
    pub(crate) local: bool,
    pub(crate) best: vsdx_inherit::Origin,
}

impl TextBlockCells {
    /// cell returns the effective cell name and whether a sheet stores it.
    pub(crate) fn cell(&mut self, name: &str) -> (vsdx_sheet::SheetCell, bool) {
        todo!()
    }
}

/// textBoxCells are the text transform cells; storing any of them
/// places the block (TextBlockInfo.Box).
pub(crate) static TEXT_BOX_CELLS: [&'static str; 7] = ["TxtPinX", "TxtPinY", "TxtWidth", "TxtHeight", "TxtLocPinX", "TxtLocPinY", "TxtAngle"];

/// textBlockBox sets tb.Box when the shape or its master stores a text
/// transform cell: place.TextBox of its effective cells, the frame the
/// drawing uses. A shape whose own transform is not derived
/// shows no box. An effective text transform cell whose value is not a
/// number (TxtWidth stored as TEXTWIDTH(TheText) with no value, which
/// Visio computes on open) leaves the box out with text_block.box in
/// omitted: its default formula would stand in for a value Visio
/// computes otherwise.
pub(crate) fn text_block_box(o: &Object, tb: &TextBlockInfo, c: &mut TextBlockCells, r: &vsdx_inherit::Resolver, s: Option<&vsdx_inherit::Shape>, f: vsdx_place::Frame, page_h: f64) {
    todo!()
}

/// textBlockOmit records that member of the text block, stored as v,
/// is not shown.
pub(crate) fn text_block_omit(o: &Object, member: &str, v: &str) {
    todo!()
}

/// textBlockInfoOf sets o.TextBlock on a shape, group or connector from
/// its effective VerticalAlign, margin cells and TextBkgnd and
/// TextBkgndTrans (docs/contract.md §3, Text blocks): VerticalAlign 0,
/// 1, 2 as top, middle, bottom; margins in points (all four, or none);
/// TextBkgnd through vsd.TextBackground, an index resolved by the
/// document's colours. It is set when the shape or its master stores
/// one of the cells (Local; values from the style sheets alone are
/// not the object's, as the HTML shows only the object's own
/// formatting), or, with all (Options.Draw or Full), on an object with
/// text. The origin is in origins.text_block when Local. A member that
/// is themed or does not parse is left out with text_block.<member> in
/// omitted, and one no sheet stores is left out silently.
pub(crate) fn text_block_info_of(o: &Object, r: &Rc<vsdx_inherit::Resolver>, s: Option<&Rc<vsdx_inherit::Shape>>, f: vsdx_place::Frame, page_h: f64, all: bool) {
    todo!()
}
