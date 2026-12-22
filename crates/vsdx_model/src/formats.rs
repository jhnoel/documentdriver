use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// formats builds the Character and Paragraph formats the HTML shows
/// for the text of shape s, whichever sheet owns the Text (ruling B78):
/// each row s has through its own sheet or its master shape is shown
/// with its effective cells (formatsCells: the shape's local cell, else
/// its master's), each field shown when it differs from the shape's
/// text style chain (inherit.Resolver.StyleBase and StyleCell; ruling
/// B90), a field that chain has no value for always. By the rule of
/// text.Formats: Style bits split into Bold, Italic and
/// Underline, Size inches to points (geom.FormatNum), Color through
/// doc.Document.Color, Font the stored face name ("Themed" omitted),
/// HorzAlign 0 to 3, Bullet, BulletStr, IndLeft, IndRight, IndFirst,
/// SpBefore, SpAfter, SpLine. It also returns the row IXs of each
/// section only a text style holds (the formats' keys are the others),
/// for textOf's note on a row the text names that no sheet stores.
/// Each section's rows are resolved once. Chunk M5.
pub(crate) fn formats(r: Option<&vsdx_inherit::Resolver>, s: Option<&vsdx_inherit::Shape>) -> (vsdx_text::Formats, FormatRows) {
    todo!()
}

/// formatsInto is formats writing into out, whose maps it clears and
/// reuses (a page walk keeps one out for all its shapes: the formats
/// only live until the shape's html is rendered).
pub(crate) fn formats_into(r: Option<&vsdx_inherit::Resolver>, s: Option<&vsdx_inherit::Shape>, out: &mut vsdx_text::Formats) -> FormatRows {
    todo!()
}

/// formatRows is the row IXs of the Character and Paragraph sections a
/// shape has only through its text style, in the resolver's order
/// (rarely any: most shapes' rows are on their own sheet or master).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FormatRows {
    pub(crate) char: Vec<i64>,
    pub(crate) para: Vec<i64>,
}

/// formatsChar builds the character format of one owner row: Style bits
/// against the inherited Style, Strikethru, Size, Color and Font, each
/// shown only when the owner stores it and it differs from the
/// inherited value. A stored value that does not parse, a Themed
/// colour or font, and a font name holding ';' show nothing.
pub(crate) fn formats_char(r: &vsdx_inherit::Resolver, owner: Option<&vsdx_inherit::Shape>, below: Option<&vsdx_inherit::Shape>, row: &mut vsdx_sheet::Key) -> vsdx_text::CharFormat {
    todo!()
}

/// formatsPara builds the paragraph format of one owner row: HorzAlign,
/// Bullet and BulletStr, the indents and spacings in points, and
/// SpLine, shown only when the owner stores the cell and it differs
/// from the inherited value.
pub(crate) fn formats_para(r: &vsdx_inherit::Resolver, owner: Option<&vsdx_inherit::Shape>, below: Option<&vsdx_inherit::Shape>, row: &mut vsdx_sheet::Key) -> vsdx_text::ParaFormat {
    todo!()
}

/// formatsCells returns the effective cell of owner (the shape whose
/// text is shown) at key, from its own sheet or its master shape
/// (inherit.Resolver.ShapeCell), and the text style chain's cell at key
/// (below is the shape's StyleBase; inherit.Resolver.StyleCell),
/// reporting whether each is present. A cell only a style holds is not
/// present: it is not the shape's formatting.
pub(crate) fn formats_cells(r: &vsdx_inherit::Resolver, owner: Option<&vsdx_inherit::Shape>, below: Option<&vsdx_inherit::Shape>, key: &vsdx_sheet::Key) -> Option<(vsdx_sheet::SheetCell, vsdx_sheet::SheetCell, bool)> {
    todo!()
}

/// formatsOnOff returns "on" when own is set and inherited is not,
/// "off" when own is clear and inherited is set, and "" when they
/// agree.
pub(crate) fn formats_on_off(own: bool, inh: bool) -> String {
    todo!()
}

/// formatsIsOn reports whether a stored boolean value is set: a number
/// other than zero, or a boolean spelling vsd.Bool accepts.
pub(crate) fn formats_is_on(v: &str) -> bool {
    todo!()
}

/// formatsBool returns a stored boolean value: a number other than
/// zero, or a boolean spelling vsd.Bool accepts, reporting false when
/// v is neither.
pub(crate) fn formats_bool(v: &str) -> Option<bool> {
    todo!()
}

/// formatsInches returns own's value in inches, reporting false when
/// own is not a number or stores the same number as the inherited
/// cell.
pub(crate) fn formats_inches(own: &vsdx_sheet::SheetCell, inh: &vsdx_sheet::SheetCell, inh_ok: bool) -> Option<f64> {
    todo!()
}

/// formatsShown returns own's value as show spells it, or "" when own
/// is not a number or show spells the inherited value the same way (so
/// Visio's two spellings of 12 pt, 0.16666666666666666 and
/// 0.1666666666666667, count as the same stored value).
pub(crate) fn formats_shown(own: &vsdx_sheet::SheetCell, inh: &vsdx_sheet::SheetCell, inh_ok: bool, show: &mut dyn FnMut(f64) -> String) -> String {
    todo!()
}

/// formatsPoints returns n inches in points as the character Size
/// shows it ("10").
pub(crate) fn formats_points(n: f64) -> String {
    todo!()
}

/// formatsLength returns n inches in points with the unit ("18pt"),
/// as the paragraph indents and spacings show it.
pub(crate) fn formats_length(n: f64) -> String {
    todo!()
}

/// formatsLineHeight returns n, a SpLine value, as the HTML shows it:
/// a negative value as a percentage ("120%"), otherwise in points
/// ("14.4pt").
pub(crate) fn formats_line_height(n: f64) -> String {
    todo!()
}

/// formatsColor returns own's colour resolved through the document,
/// or "" when it does not resolve or resolves to the inherited
/// colour.
pub(crate) fn formats_color(r: &vsdx_inherit::Resolver, own: &vsdx_sheet::SheetCell, inh: &vsdx_sheet::SheetCell, inh_ok: bool) -> String {
    todo!()
}

/// formatsFont returns own's face name, or "" when it is empty,
/// Themed, holds ';' (htmlx.StyleDecls would split it), or stores the
/// same name as the inherited cell. A name holding ';' is left out of
/// the format, with an omission on the object ("font name with ';' not
/// shown") recorded by the caller that owns the object; it is kept on
/// write as every unshown cell.
pub(crate) fn formats_font(own: &vsdx_sheet::SheetCell, inh: &vsdx_sheet::SheetCell, inh_ok: bool) -> String {
    todo!()
}

/// formatsAlign returns own's HorzAlign as the HTML shows it ("left",
/// "center", "right", "justify"), or "" when it is not a number,
/// stores the same number as the inherited cell, or is outside 0 to 3
/// (Visio's force-justify 4 is kept on write, not shown).
pub(crate) fn formats_align(own: &vsdx_sheet::SheetCell, inh: &vsdx_sheet::SheetCell, inh_ok: bool) -> String {
    todo!()
}
