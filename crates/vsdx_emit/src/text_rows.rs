use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Base returns the value a text row of the shape takes from below it
/// (its master shape's row of the same IX, else the style chain): the
/// stored V of cell in row ix of section (vsd.SectionCharacter or
/// vsd.SectionParagraph), and false when no sheet below stores it.
pub type Base = Rc<dyn Fn(&str, i64, &str) -> Option<String>>;

/// charRowCells are the cells CanonicalTextXML writes on every
/// Character row, in Visio's order.
pub(crate) static CHAR_ROW_CELLS: &'static [&'static str] = &["Font", "Color", "Style", "Size", "Strikethru"];

/// paraRowCells are the cells CanonicalTextXML writes on every
/// Paragraph row, in Visio's order.
pub(crate) static PARA_ROW_CELLS: &'static [&'static str] = &[
    "IndFirst",
    "IndLeft",
    "IndRight",
    "SpLine",
    "SpBefore",
    "SpAfter",
    "HorzAlign",
    "Bullet",
    "BulletStr",
];

/// storedMark starts a format value that is a cell's stored value, to
/// be written as it is rather than converted from the html's form.
pub(crate) const STORED_MARK: &str = "\u{0}";

/// Stored returns v marked as a cell's stored value: a CharFormat or
/// ParaFormat field holding it makes CanonicalTextXML write v as the
/// cell's V unconverted (text.set writes the text style's stored value
/// this way; ruling B90). ParseHTML never produces the mark.
pub fn stored(v: &str) -> String {
    todo!()
}

/// stored reports whether v is a Stored value, and its stored text.
pub(crate) fn stored_(v: &str) -> Option<String> {
    todo!()
}

/// zeroDefault lists the cells whose value is 0 when no sheet stores
/// one (Visio's default for an absent bit or flag).
pub(crate) static ZERO_DEFAULT: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([("Bullet", true), ("Strikethru", true), ("Style", true)]));

/// CanonicalTextXML returns the Character and Paragraph sections and the
/// Text element of b in the form Visio writes and LibreOffice reads the
/// same way: rows numbered in text order (text.Renumber), one Character
/// row for each stretch of runs and one Paragraph row for each stretch
/// of paragraphs, and every row holding the same cells (charRowCells,
/// paraRowCells). A cell the row's format sets holds that value; the
/// others hold base's value with F="Inh", Visio's form for an inherited
/// cell, which read shows as no formatting; a cell base does not have
/// is left out, except Style, Strikethru and Bullet, which hold 0 with
/// F="Inh", and a Themed value is left out. A field holding a Stored
/// value is written as that stored text, and ParaFormat.BulletOff
/// writes Bullet 0.
///
/// LibreOffice's import takes row 0 as the defaults of every other row
/// and drops an empty row, so a row that leaves a cell out shows row
/// 0's value there (a plain run after a bold one is drawn bold):
/// writing every cell on every row removes that dependence. A body
/// with no runs has no Character section and one with no paragraphs no
/// Paragraph section.
pub fn canonical_text_xml(b: &vsdx_text::Body, f: &vsdx_text::Formats, base: Option<&mut dyn FnMut(&str, i64, &str) -> Option<String>>) -> std::result::Result<(Vec<u8>, Vec<u8>), gostd::Error> {
    todo!()
}

/// rowCells collects one row's cells by name: own values, written as
/// plain cells, and inherited ones, written with F="Inh".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowCells {
    pub(crate) own: std::collections::BTreeMap<String, String>,
}

impl RowCells {
    /// write writes the cells of names to b: the own value when there is
    /// one, else base's (escaped) with F="Inh", else 0 with F="Inh" for a
    /// zeroDefault cell; a Themed base value is left out.
    pub(crate) fn write(&self, b: &mut String, section: &str, ix: i64, names: &[String], base: &mut dyn FnMut(&str, i64, &str) -> Option<String>) {
        todo!()
    }
}

/// canonicalCharCells returns the cells of Character row ix for cf: the
/// Style bits cf sets over base's bits, and Font, Color, Size and
/// Strikethru from cf or base.
pub(crate) fn canonical_char_cells(ix: i64, cf: &mut vsdx_text::CharFormat, base: &mut dyn FnMut(&str, i64, &str) -> Option<String>) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// canonicalParaCells returns the cells of Paragraph row ix for pf, each
/// from pf or base.
pub(crate) fn canonical_para_cells(ix: i64, pf: &mut vsdx_text::ParaFormat, base: &mut dyn FnMut(&str, i64, &str) -> Option<String>) -> std::result::Result<String, gostd::Error> {
    todo!()
}
