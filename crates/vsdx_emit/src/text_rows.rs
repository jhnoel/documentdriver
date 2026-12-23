use crate::*;
use gostd::bail;
use gostd::fmt::q;
use ooxml_xmlscan::escape_attr;
use std::collections::HashMap;
use std::fmt::Write;
use std::rc::Rc;
use vsdx_vsd::{ELEM_SECTION, SECTION_CHARACTER, SECTION_PARAGRAPH};

/// Base returns the value a text row of the shape takes from below it
/// (its master shape's row of the same IX, else the style chain): the
/// stored V of cell in row ix of section (vsd.SectionCharacter or
/// vsd.SectionParagraph), and false when no sheet below stores it.
pub type Base = Rc<dyn Fn(&str, i64, &str) -> Option<String>>;

/// charRowCells are the cells CanonicalTextXML writes on every
/// Character row, in Visio's order.
pub(crate) static CHAR_ROW_CELLS: &[&str] = &["Font", "Color", "Style", "Size", "Strikethru"];

/// paraRowCells are the cells CanonicalTextXML writes on every
/// Paragraph row, in Visio's order.
pub(crate) static PARA_ROW_CELLS: &[&str] = &[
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
    format!("{STORED_MARK}{v}")
}

/// stored reports whether v is a Stored value, and its stored text.
pub(crate) fn stored_(v: &str) -> Option<&str> {
    v.strip_prefix(STORED_MARK)
}

/// zeroDefault lists the cells whose value is 0 when no sheet stores
/// one (Visio's default for an absent bit or flag).
pub(crate) static ZERO_DEFAULT: &[&str] = &["Style", "Strikethru", "Bullet"];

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
pub fn canonical_text_xml(
    b: &vsdx_text::Body,
    f: &vsdx_text::Formats,
    base: Option<&Base>,
) -> std::result::Result<(Vec<u8>, Vec<u8>), gostd::Error> {
    let none: Base = Rc::new(|_, _, _| None);
    let base = base.unwrap_or(&none);
    let (b, f) = vsdx_text::renumber(b, f);
    let runs = b.paras.iter().any(|p| !p.runs.is_empty());
    let mut sec = String::new();
    if runs {
        let _ = write!(sec, "<{ELEM_SECTION} N='{SECTION_CHARACTER}'>");
        for ix in 0..f.char.len() as i64 {
            let row = f.char.get(&ix).cloned().unwrap_or_default();
            write_row(&mut sec, ix, &canonical_char_cells(ix, &row, base)?);
        }
        let _ = write!(sec, "</{ELEM_SECTION}>");
    }
    if !b.paras.is_empty() {
        let _ = write!(sec, "<{ELEM_SECTION} N='{SECTION_PARAGRAPH}'>");
        for ix in 0..f.para.len() as i64 {
            let row = f.para.get(&ix).cloned().unwrap_or_default();
            write_row(&mut sec, ix, &canonical_para_cells(ix, &row, base)?);
        }
        let _ = write!(sec, "</{ELEM_SECTION}>");
    }
    let text_el = text_element_(&b, runs, !b.paras.is_empty())?;
    Ok((sec.into_bytes(), text_el))
}

/// rowCells collects one row's cells by name: own values, written as
/// plain cells, and inherited ones, written with F="Inh".
#[derive(Default)]
pub(crate) struct RowCells {
    pub(crate) own: HashMap<&'static str, String>,
}

impl RowCells {
    /// set records the own value v of cell name, escaped.
    fn set(&mut self, name: &'static str, v: &str) {
        self.own.insert(name, escape_attr(v, b'\'').into_owned());
    }

    /// write writes the cells of names to b: the own value when there is
    /// one, else base's (escaped) with F="Inh", else 0 with F="Inh" for a
    /// zeroDefault cell; a Themed base value is left out.
    pub(crate) fn write(
        &self,
        b: &mut String,
        section: &str,
        ix: i64,
        names: &[&str],
        base: &Base,
    ) {
        for &n in names {
            if let Some(v) = self.own.get(n) {
                write_cell(b, n, v);
                continue;
            }
            match base(section, ix, n) {
                Some(v) if v == vsdx_vsd::VALUE_THEMED => {}
                Some(v) => {
                    write_formula_cell(b, n, &escape_attr(&v, b'\''), vsdx_vsd::FORMULA_INHERITED)
                }
                None if ZERO_DEFAULT.contains(&n) => {
                    write_formula_cell(b, n, ZERO, vsdx_vsd::FORMULA_INHERITED)
                }
                None => {}
            }
        }
    }
}

/// canonicalCharCells returns the cells of Character row ix for cf: the
/// Style bits cf sets over base's bits, and Font, Color, Size and
/// Strikethru from cf or base.
pub(crate) fn canonical_char_cells(
    ix: i64,
    cf: &vsdx_text::CharFormat,
    base: &Base,
) -> std::result::Result<String, gostd::Error> {
    let mut rc = RowCells::default();
    if !cf.bold.is_empty() || !cf.italic.is_empty() || !cf.underline.is_empty() {
        let below = base(SECTION_CHARACTER, ix, "Style").and_then(|v| vsdx_vsd::number(&v));
        let mut bits = below.map_or(0, to_int);
        for (value, bit) in [(&cf.bold, 1), (&cf.italic, 2), (&cf.underline, 4)] {
            match value.as_str() {
                "" => {}
                "on" => bits |= bit,
                "off" => bits &= !bit,
                _ => bail!(
                    "vsdx emit: CanonicalTextXML: character row {ix}: style value {} is not on, off or empty",
                    q(value)
                ),
            }
        }
        rc.own.insert("Style", bits.to_string());
    }
    if let Some(v) = stored_(&cf.size) {
        rc.set("Size", v);
    } else if !cf.size.is_empty() {
        rc.own.insert("Size", points_inches(ix, "Size", &cf.size)?);
    }
    if let Some(v) = stored_(&cf.color) {
        rc.set("Color", v);
    } else if !cf.color.is_empty() {
        if vsdx_vsd::color(&cf.color).is_none() {
            bail!(
                "vsdx emit: CanonicalTextXML: character row {ix}: color {} is not #RRGGBB",
                q(&cf.color)
            );
        }
        rc.set("Color", &cf.color);
    }
    if !cf.font.is_empty() {
        rc.set("Font", stored_(&cf.font).unwrap_or(&cf.font));
    }
    if let Some(v) = stored_(&cf.strike) {
        rc.set("Strikethru", v);
    } else {
        match cf.strike.as_str() {
            "" => {}
            "on" => rc.set("Strikethru", ONE),
            "off" => rc.set("Strikethru", ZERO),
            strike => bail!(
                "vsdx emit: CanonicalTextXML: character row {ix}: strikethru {} is not on, off or empty",
                q(strike)
            ),
        }
    }
    let mut b = String::new();
    rc.write(&mut b, SECTION_CHARACTER, ix, CHAR_ROW_CELLS, base);
    Ok(b)
}

/// canonicalParaCells returns the cells of Paragraph row ix for pf, each
/// from pf or base.
pub(crate) fn canonical_para_cells(
    ix: i64,
    pf: &vsdx_text::ParaFormat,
    base: &Base,
) -> std::result::Result<String, gostd::Error> {
    let mut rc = RowCells::default();
    if let Some(v) = stored_(&pf.align) {
        rc.set("HorzAlign", v);
    } else {
        match pf.align.as_str() {
            "" => {}
            "left" => rc.set("HorzAlign", "0"),
            "center" => rc.set("HorzAlign", "1"),
            "right" => rc.set("HorzAlign", "2"),
            "justify" => rc.set("HorzAlign", "3"),
            align => bail!(
                "vsdx emit: CanonicalTextXML: paragraph row {ix}: align {} is not left, center, right, justify or empty",
                q(align)
            ),
        }
    }
    if pf.bullet {
        rc.set("Bullet", ONE);
    } else if pf.bullet_off {
        rc.set("Bullet", ZERO);
    }
    if !pf.bullet_char.is_empty() {
        rc.set(
            "BulletStr",
            stored_(&pf.bullet_char).unwrap_or(&pf.bullet_char),
        );
    }
    for (name, value) in [
        ("IndLeft", &pf.margin_left),
        ("IndRight", &pf.margin_right),
        ("IndFirst", &pf.indent),
        ("SpBefore", &pf.space_before),
        ("SpAfter", &pf.space_after),
    ] {
        if let Some(v) = stored_(value) {
            rc.set(name, v);
        } else if !value.is_empty() {
            rc.own.insert(name, points_inches(ix, name, value)?);
        }
    }
    if let Some(v) = stored_(&pf.line_height) {
        rc.set("SpLine", v);
    } else if !pf.line_height.is_empty() {
        rc.own
            .insert("SpLine", line_height_inches(ix, &pf.line_height)?);
    }
    let mut b = String::new();
    rc.write(&mut b, SECTION_PARAGRAPH, ix, PARA_ROW_CELLS, base);
    Ok(b)
}

/// to_int converts f as Go's int conversion does on amd64: truncated,
/// and the smallest integer when it does not fit.
fn to_int(f: f64) -> i64 {
    if (-9223372036854775808.0..9223372036854775808.0).contains(&f) {
        f as i64
    } else {
        i64::MIN
    }
}
