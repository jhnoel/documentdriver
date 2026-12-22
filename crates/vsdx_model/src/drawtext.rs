use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// TextBlock is an object's text placed for drawing: Frame maps the
/// block's own space (points, y down, origin at its top-left corner, W
/// by H) to the view; Margin is left, top, right and bottom in points;
/// VAlign is "top", "middle" or "bottom"; Paras are the paragraphs with
/// their effective formatting (after master, style and theme
/// inheritance), unlike the HTML read shows, which carries only what
/// the shape itself stores.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBlock {
    pub frame: geom::Affine,
    pub w: f64,
    pub h: f64,
    pub margin: [f64; 4],
    pub v_align: String,
    pub paras: Vec<TextPara>,
}

/// TextPara is one paragraph: Align "left", "center", "right" or
/// "justify", Bullet the bullet text ("" for none), LineSpacing the
/// line height as a multiple of the font size (SpLine as a negative
/// percentage; 0 when single or in points) and its runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextPara {
    pub align: String,
    pub bullet: String,
    pub line_spacing: f64,
    pub runs: Vec<TextRun>,
}

/// TextRun is a stretch of text under one effective character style,
/// or a line break (Br).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub br: bool,
    pub style: CharStyle,
}

/// CharStyle is a run's effective character formatting: Font the face
/// name ("" when not derived or themed), Size in points (0 when not
/// derived), Color "#RRGGBB" ("" when not derived) and the style bits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharStyle {
    pub font: String,
    pub size: f64,
    pub color: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

/// textBlockOf sets d.Text from the shape's text (the Text it shows,
/// as textOf reads it) and its effective text block cells. A text block
/// cell that no sheet stores takes the value of Visio's default formula
/// (the block is the shape's box, its pin at the centre); a margin or
/// vertical alignment that is not derived is 0 or middle, with a note.
pub(crate) fn text_block_of(d: &Drawing, r: Option<&vsdx_inherit::Resolver>, s: Option<&vsdx_inherit::Shape>, t: &vsdx_place::Transform, f: vsdx_place::Frame, page_h: f64) {
    todo!()
}

/// textCells returns the effective text transform cells of the shape
/// (place.TextCells); a cell no sheet stores takes the value of
/// Visio's default formula (place.DefaultText).
pub(crate) fn text_cells(r: &vsdx_inherit::Resolver, s: Option<&vsdx_inherit::Shape>, t: &vsdx_place::Transform) -> vsdx_place::TextCells {
    todo!()
}

/// textFrame returns the frame of the shape's text block and its width
/// and height in points (place.TextFrame of its effective cells).
pub(crate) fn text_frame(r: &vsdx_inherit::Resolver, s: Option<&vsdx_inherit::Shape>, t: &vsdx_place::Transform, f: vsdx_place::Frame, page_h: f64) -> (geom::Affine, f64, f64) {
    todo!()
}

/// rowKeys maps the row IX of each effective row of section to its key.
pub(crate) fn row_keys(r: &vsdx_inherit::Resolver, s: Option<&vsdx_inherit::Shape>, section: &str) -> std::collections::BTreeMap<i64, vsdx_sheet::Key> {
    todo!()
}

/// rowCell returns the effective cell name of row k; a row the shape
/// has no key for (k zero) has no cells.
pub(crate) fn row_cell(r: &vsdx_inherit::Resolver, s: Option<&vsdx_inherit::Shape>, k: &mut vsdx_sheet::Key, name: &str) -> Option<vsdx_sheet::SheetCell> {
    todo!()
}

/// rowEffective returns the effective cell name of row k as
/// inherit.Resolver.Effective gives it, a Themed cell's theme value
/// included; a row the shape has no key for (k zero) has no cells.
pub(crate) fn row_effective(r: &vsdx_inherit::Resolver, s: Option<&vsdx_inherit::Shape>, k: &mut vsdx_sheet::Key, name: &str) -> Option<vsdx_sheet::SheetCell> {
    todo!()
}

/// effectiveChar returns the effective style of Character row k.
pub(crate) fn effective_char(r: Option<&vsdx_inherit::Resolver>, s: Option<&vsdx_inherit::Shape>, k: &vsdx_sheet::Key) -> CharStyle {
    todo!()
}

/// effectivePara returns the effective formatting of Paragraph row k,
/// without runs.
pub(crate) fn effective_para(r: &vsdx_inherit::Resolver, s: Option<&vsdx_inherit::Shape>, k: &vsdx_sheet::Key) -> TextPara {
    todo!()
}
