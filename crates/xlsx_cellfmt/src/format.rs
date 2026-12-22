use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Format is a cell format in range.format's fields. A nil field is one
/// the format leaves at Excel's default (General, not bold, no fill, no
/// border, general and bottom alignment, no wrap) or one that cannot be
/// shown faithfully in these fields (Of says why); a set one is what
/// range.format would write to give a cell that format.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct Format {
    #[tag(json = "number_format,omitempty")]
    pub number_format: Option<String>,
    #[tag(json = "bold,omitempty")]
    pub bold: Option<bool>,
    #[tag(json = "italic,omitempty")]
    pub italic: Option<bool>,
    #[tag(json = "underline,omitempty")]
    pub underline: Option<bool>,
    #[tag(json = "color,omitempty")]
    pub color: Option<String>,
    #[tag(json = "fill,omitempty")]
    pub fill: Option<String>,
    #[tag(json = "align,omitempty")]
    pub align: Option<String>,
    #[tag(json = "valign,omitempty")]
    pub valign: Option<String>,
    #[tag(json = "wrap,omitempty")]
    pub wrap: Option<bool>,
    #[tag(json = "border,omitempty")]
    pub border: Option<String>,
    #[tag(json = "border_color,omitempty")]
    pub border_color: Option<String>,
}

/// Lists are the styles part's lists as stored: custom number formats by
/// id, and the bytes of each font, fill, border and cellXfs xf element
/// in order (an element's index is its id).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    pub num_fmts: std::collections::BTreeMap<i64, String>,
    pub fonts: Vec<String>,
    pub fills: Vec<String>,
    pub borders: Vec<String>,
    pub xfs: Vec<String>,
    /// Dxfs are the bytes of each dxfs entry (the differential formats
    /// conditional formats name by dxfId), in index order: sml.Entries,
    /// as for the other lists, so an mc:AlternateContent is its
    /// Fallback's dxf (Hancell wraps entries so, apache-poi
    /// style-alternate-content.xlsx).
    pub dxfs: Vec<String>,
    /// DxfsAmbiguous is a dxfs list holding an mc:AlternateContent whose
    /// branches differ in entries (sml.Entries): Dxfs holds the entries
    /// before it, and which entry a dxfId at or past len(Dxfs) names is
    /// not derived, so none is shown there and none is appended. It
    /// blocks no other style, unlike Ambiguous.
    pub dxfs_ambiguous: bool,
    /// Ambiguous names the first of fonts, fills, borders and cellXfs
    /// whose entries cannot be indexed ("" when all can): it holds an
    /// mc:AlternateContent whose branches differ in entries
    /// (sml.Entries). Its list holds the entries before it only.
    pub ambiguous: String,
    /// Strict is a styles part in the Strict namespace.
    pub strict: bool,
}

/// The reasons Of gives for a field it leaves out (a note's reason: no
/// document text but a style id).
pub const REASON_THEME_COLOR: &str = "a font, fill or border colour from the theme or the indexed palette is not shown (range.format writes RRGGBB)";

pub const REASON_UNDERLINE: &str = "an underline other than single is not shown";

pub const REASON_PATTERN: &str = "a fill other than a solid colour is not shown";

pub const REASON_BORDER_EDGES: &str = "a border whose four edges differ is not shown (range.format sets all four)";

pub const REASON_UNREADABLE: &str = "a style that does not parse or names a font, fill or border the styles part does not have is not shown";

pub const REASON_NO_FORMAT_CODE: &str = "a number format id with no code is not shown";

pub const REASON_OUT_OF_CELL_XFS: &str = "a cell whose style index is not in cellXfs is not shown";

pub const REASON_BAD_VALUE: &str = "an alignment or border style the schema does not allow is not shown";

pub const REASON_FONT_FACE: &str = "a font name or size other than the workbook's default font is not shown";

/// Of returns cellXfs entry xf's format and the reasons for each field it
/// leaves out, in a fixed order without repeats. Rules, each the inverse
/// of what range.format writes:
///   - number_format: the xf's numFmtId as a code (a custom numFmt, else
///     the built-in one); General is the default and is not shown.
///   - bold, italic, underline: the font's <b>, <i>, <u> (val absent,
///     "1" or "true"; underline "single"); false is not shown.
///   - color, fill, border_color: an rgb="FFRRGGBB" colour as RRGGBB,
///     upper case; fill only for patternType="solid" (its fgColor).
///   - border: the style of all four edges (left or start, right or end,
///     top, bottom) when they are the same and not none.
///   - align, valign, wrap: the xf's <alignment> horizontal (not
///     general), vertical (not bottom) and wrapText.
pub fn of(l: &Lists, xf: i64) -> (Format, Vec<String>) {
    todo!()
}

/// reasons collects distinct reasons in the order first given.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Reasons {
    pub(crate) list: Vec<String>,
}

impl Reasons {
    /// add records reason once.
    pub(crate) fn add(&mut self, reason: &str) {
        todo!()
    }
}

/// listed returns the element of list that xf's attribute attr names (0
/// when absent); false, with a reason, when it is out of range or does
/// not parse.
pub(crate) fn listed(list: &[String], xf: &Element, attr: &str, why: &mut Reasons) -> Option<Element> {
    todo!()
}

/// numberFormat sets f's number format from xf's numFmtId.
pub(crate) fn number_format(l: &Lists, xf: &Element, f: &mut Format, why: &mut Reasons) {
    todo!()
}

/// fontFields sets bold, italic, underline and color from a <font>; a
/// colour, name or size the same as the workbook's default font (base,
/// font 0) is the default.
pub(crate) fn font_fields(font: &Element, base: &Element, f: &mut Format, why: Option<&mut Reasons>) {
    todo!()
}

/// fillField sets fill from a <fill> whose patternFill is solid.
pub(crate) fn fill_field(fill: &Element, f: &mut Format, why: Option<&mut Reasons>) {
    todo!()
}

/// borderFields sets border and border_color from a <border> whose four
/// edges share a style.
pub(crate) fn border_fields(border: &Element, f: &mut Format, why: &mut Reasons) {
    todo!()
}

/// edge is one border edge: its style, and its colour (auto: the
/// automatic colour; known: an opaque RRGGBB in color).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Edge {
    pub(crate) style: String,
    pub(crate) color: String,
    pub(crate) auto: bool,
    pub(crate) known: bool,
}

/// styleOf returns an edge's style, "none" when it has none.
pub(crate) fn style_of(e: &Edge) -> String {
    todo!()
}

/// alignment sets align, valign and wrap from xf's <alignment>.
pub(crate) fn alignment(xf: &Element, f: &mut Format, why: &mut Reasons) {
    todo!()
}

/// sameAttrs reports whether a and b have the same attributes with the
/// same decoded values, in any order.
pub(crate) fn same_attrs(a: &Element, b: &Element) -> bool {
    todo!()
}

/// on reports whether a boolean font property (<b>, <i>) is on: val
/// absent, "1" or "true".
pub(crate) fn on(e: &Element) -> bool {
    todo!()
}

/// opaqueRGB returns a colour element's rgb as RRGGBB, upper case, when
/// it is rgb="FFRRGGBB"; otherwise false, and when why is set a reason
/// (a theme, indexed or translucent colour). An auto colour is false
/// without a reason.
pub(crate) fn opaque_rgb(c: &Element, why: Option<&mut Reasons>) -> Option<String> {
    todo!()
}

/// isHex reports whether s is all hexadecimal digits.
pub(crate) fn is_hex(s: &str) -> bool {
    todo!()
}

/// ptr returns a pointer to v.
pub(crate) fn ptr<T: Clone + 'static>(v: &T) -> T {
    todo!()
}

impl Format {
    /// Key is a text equal for two Formats exactly when every field is: the
    /// grouping key of read's style regions.
    pub fn key(&self) -> String {
        todo!()
    }

    /// Empty reports whether f sets no field.
    pub fn empty(&self) -> bool {
        todo!()
    }
}
