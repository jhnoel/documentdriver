use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// valignCells maps text_block.valign to the stored VerticalAlign.
pub(crate) static VALIGN_CELLS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([("bottom", "2"), ("middle", "1"), ("top", "0")]));

/// marginCells are the margin cells in text_block.margins order.
pub(crate) static MARGIN_CELLS: [&'static str; 4] = ["LeftMargin", "TopMargin", "RightMargin", "BottomMargin"];

/// setTextBlock applies s.TextBlock to the shape at s.At (resolved
/// through aliases) and returns the changed address when it wrote
/// anything: box and angle through textBoxCells; valign as VerticalAlign 0, 1 or 2; margins (in the plan's
/// units) as LeftMargin, TopMargin, RightMargin and BottomMargin in
/// inches with U="PT", the form Visio stores; background "none" as
/// TextBkgnd 0 (and TextBkgndTrans 0 when one is stored that is not),
/// a colour as TextBkgnd #RRGGBB with TextBkgndTrans the transparency
/// as a fraction (0 when none is given). A cell whose shown value
/// already equals the wanted one is not written, so writing back what
/// read shows changes nothing. A cell whose effective formula is
/// outside formula.Allowed refuses with operation_failed at
/// text_block, before anything is written; the shape refusals are
/// setStyle's (loadStyleShape, shapeRefusal), and a picture or kind
/// other is operation_failed at at.
pub(crate) fn set_text_block(ws: &vsdx_edit::Workspace, s: &ObjectSetSpec, aliases: &std::collections::BTreeMap<String, String>, units: &str) -> std::result::Result<(Vec<String>, String), gostd::Error> {
    todo!()
}

/// numberEquals reports whether the stored value got is the number v.
pub(crate) fn number_equals(got: &str, v: &str) -> bool {
    todo!()
}

/// textBg is a shape's effective text background: none, or a colour.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextBg {
    pub(crate) none: bool,
    pub(crate) hex: String,
}

/// textBgOf returns the effective TextBkgnd of st (vsd.TextBackground,
/// an index resolved through the document's colours); false when no
/// sheet stores it, it is themed, or it does not resolve.
pub(crate) fn text_bg_of(st: &StyleShape) -> Option<TextBg> {
    todo!()
}
