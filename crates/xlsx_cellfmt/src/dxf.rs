use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// The reasons OfDxf gives for what a differential format (a dxfs/dxf
/// entry, which conditional formats name by dxfId) holds that its
/// fields do not show.
pub const REASON_DXF_FONT: &str = "a conditional format's font property other than bold, italic, underline and colour (a size, a name, a strikethrough) is not shown";

pub const REASON_DXF_NUM_FMT: &str = "a conditional format's number format is not shown";

pub const REASON_DXF_OTHER: &str = "a conditional format's alignment or protection is not shown";

pub const REASON_DXF_FILL: &str = "a conditional format's fill other than one solid colour (bgColor, as Excel stores it) is not shown";

/// OfDxf returns differential format dxf (one <dxf> element's bytes) in
/// range.format's fields and the reasons for what it holds that they do
/// not show, in a fixed order without repeats. A dxf sets only what it
/// names, so a false is shown too:
///   - bold, italic: the font's <b>, <i>: true when val is absent, "1" or
///     "true", false otherwise (Excel's <b val="0"/>);
///   - underline: <u> single (val absent) true, none false;
///   - color: the font's rgb="FFRRGGBB" colour as RRGGBB;
///   - fill: a patternFill whose patternType is absent or solid, its
///     bgColor rgb="FFRRGGBB" (a dxf's solid fill colour is its bgColor:
///     Excel writes <fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill>,
///     apache-poi NewStyleConditionalFormattings.xlsx), with no fgColor
///     or the automatic one (indexed 64);
///   - border, border_color: as Of reads a cell's border.
///
/// Never shown, each with a reason: a number format, an alignment or
/// protection, a font size, name or other property, a theme or indexed
/// colour, a pattern or gradient fill, unequal border edges.
pub fn of_dxf(dxf: &str) -> (Format, Vec<String>) {
    todo!()
}

/// dxfFont sets bold, italic, underline and color from a dxf's <font>.
pub(crate) fn dxf_font(font: &Element, f: &mut Format, why: Option<&mut Reasons>) {
    todo!()
}

/// dxfFill sets fill from a dxf's <fill>: a solid (or untyped)
/// patternFill's bgColor.
pub(crate) fn dxf_fill(fill: &Element, f: &mut Format, why: Option<&mut Reasons>) {
    todo!()
}
