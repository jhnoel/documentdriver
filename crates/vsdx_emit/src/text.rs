use crate::*;
use gostd::bail;
use gostd::fmt::q;
use gostd::strconv::parse_float;
use ooxml_xmlscan::{escape_attr, escape_text};
use std::fmt::Write;
use vsdx_vsd::{
    ELEM_CHAR_MARK, ELEM_FIELD, ELEM_PARA_MARK, ELEM_ROW, ELEM_SECTION, ELEM_TEXT,
    SECTION_CHARACTER, SECTION_PARAGRAPH, format_inches,
};

/// TextXML returns the Character and Paragraph Section elements for the
/// formats (cells only for what a format sets: Style bits, Size in
/// inches, Color, Font, Strikethru; HorzAlign, Bullet, BulletStr,
/// IndLeft, IndRight, IndFirst, SpBefore, SpAfter, SpLine) and the Text
/// element: cp and pp markers where the row changes, a line feed
/// between paragraphs and after the last when Terminated, U+2028 for a
/// break, fld elements for field runs (their Field rows are kept by
/// the caller). Chunk K5b.
pub fn text_xml(
    b: &vsdx_text::Body,
    f: &vsdx_text::Formats,
) -> std::result::Result<(Vec<u8>, Vec<u8>), gostd::Error> {
    if let Some(ix) = f.char.keys().find(|ix| **ix < 0) {
        bail!("vsdx emit: TextXML: character row {ix} is negative");
    }
    if let Some(ix) = f.para.keys().find(|ix| **ix < 0) {
        bail!("vsdx emit: TextXML: paragraph row {ix} is negative");
    }
    let char_sec = char_section(f)?;
    let para_sec = para_section(f)?;
    let text_el = text_element_(b, char_sec.is_some(), para_sec.is_some())?;
    let sections = char_sec.unwrap_or_default() + &para_sec.unwrap_or_default();
    Ok((sections.into_bytes(), text_el))
}

/// TextElement returns the Text element of b with every cp and pp
/// marker its runs and paragraphs name (IX 0 and up), for a write that
/// keeps the shape's rows (text.set's words-only change, ruling B90).
pub fn text_element(b: &vsdx_text::Body) -> std::result::Result<Vec<u8>, gostd::Error> {
    text_element_(b, true, true)
}

/// textElement writes the Text element of b: cp markers where the run's
/// row changes when chars is set, pp markers where the paragraph's row
/// changes when paras is set, line feeds between paragraphs (and after
/// the last when Terminated), U+2028 for a break and fld elements for
/// field runs.
pub(crate) fn text_element_(
    b: &vsdx_text::Body,
    chars: bool,
    paras: bool,
) -> std::result::Result<Vec<u8>, gostd::Error> {
    let mut out = format!("<{ELEM_TEXT}>");
    let (mut cur_cp, mut cur_pp) = (-1, -1);
    for (i, para) in b.paras.iter().enumerate() {
        if para.pp < -1 {
            bail!(
                "vsdx emit: TextXML: paragraph {i} pp {} is below -1",
                para.pp
            );
        }
        if i > 0 {
            out.push('\n');
        }
        if paras && para.pp >= 0 && para.pp != cur_pp {
            let _ = write!(out, "<{ELEM_PARA_MARK} IX='{}'/>", para.pp);
            cur_pp = para.pp;
        }
        for (j, run) in para.runs.iter().enumerate() {
            if run.cp < -1 {
                bail!(
                    "vsdx emit: TextXML: paragraph {i} run {j} cp {} is below -1",
                    run.cp
                );
            }
            if run.field < -1 {
                bail!(
                    "vsdx emit: TextXML: paragraph {i} run {j} field {} is below -1",
                    run.field
                );
            }
            if chars && run.cp >= 0 && run.cp != cur_cp {
                let _ = write!(out, "<{ELEM_CHAR_MARK} IX='{}'/>", run.cp);
                cur_cp = run.cp;
            }
            if run.br {
                out.push('\u{2028}');
            } else if run.field < 0 && !run.ref_.is_empty() {
                bail!(
                    "vsdx emit: TextXML: paragraph {i} run {j}: field {} is not resolved to a Field row (the writing op maps it first)",
                    run.ref_
                );
            } else if run.field >= 0 {
                let _ = write!(
                    out,
                    "<{ELEM_FIELD} IX='{}'>{}</{ELEM_FIELD}>",
                    run.field,
                    escape_text(&run.text)
                );
            } else {
                out.push_str(&escape_text(&run.text));
            }
        }
    }
    if b.terminated && !b.paras.is_empty() {
        out.push('\n');
    }
    let _ = write!(out, "</{ELEM_TEXT}>");
    Ok(out.into_bytes())
}

/// charSection returns the Character Section with rows 0..last for the
/// character formats, or nil when every character format is empty.
pub(crate) fn char_section(
    f: &vsdx_text::Formats,
) -> std::result::Result<Option<String>, gostd::Error> {
    if f.char.values().all(empty_char) {
        return Ok(None);
    }
    let last = f.char.keys().next_back().copied().unwrap_or(-1);
    let mut b = format!("<{ELEM_SECTION} N='{SECTION_CHARACTER}'>");
    for ix in 0..=last {
        let row = f.char.get(&ix).cloned().unwrap_or_default();
        write_row(&mut b, ix, &char_cells(ix, &row)?);
    }
    let _ = write!(b, "</{ELEM_SECTION}>");
    Ok(Some(b))
}

/// paraSection returns the Paragraph Section with rows 0..last for the
/// paragraph formats, or nil when every paragraph format is empty.
pub(crate) fn para_section(
    f: &vsdx_text::Formats,
) -> std::result::Result<Option<String>, gostd::Error> {
    if f.para.values().all(empty_para) {
        return Ok(None);
    }
    let last = f.para.keys().next_back().copied().unwrap_or(-1);
    let mut b = format!("<{ELEM_SECTION} N='{SECTION_PARAGRAPH}'>");
    for ix in 0..=last {
        let row = f.para.get(&ix).cloned().unwrap_or_default();
        write_row(&mut b, ix, &para_cells(ix, &row)?);
    }
    let _ = write!(b, "</{ELEM_SECTION}>");
    Ok(Some(b))
}

/// emptyChar reports whether cf sets no character cell.
pub(crate) fn empty_char(cf: &vsdx_text::CharFormat) -> bool {
    *cf == vsdx_text::CharFormat::default()
}

/// emptyPara reports whether pf sets no paragraph cell.
pub(crate) fn empty_para(pf: &vsdx_text::ParaFormat) -> bool {
    *pf == vsdx_text::ParaFormat::default()
}

/// charCells returns the cells of one Character row ix in the order
/// Style, Size, Color, Font, Strikethru.
pub(crate) fn char_cells(
    ix: i64,
    cf: &vsdx_text::CharFormat,
) -> std::result::Result<String, gostd::Error> {
    let mut b = String::new();
    if !cf.bold.is_empty() || !cf.italic.is_empty() || !cf.underline.is_empty() {
        let mut bits = 0;
        for (value, bit) in [(&cf.bold, 1), (&cf.italic, 2), (&cf.underline, 4)] {
            match value.as_str() {
                "" | "off" => {}
                "on" => bits |= bit,
                _ => bail!(
                    "vsdx emit: TextXML: character row {ix}: style value {} is not on, off or empty",
                    q(value)
                ),
            }
        }
        write_cell(&mut b, "Style", &bits.to_string());
    }
    if !cf.size.is_empty() {
        write_cell(&mut b, "Size", &points_inches(ix, "Size", &cf.size)?);
    }
    if !cf.color.is_empty() {
        if vsdx_vsd::color(&cf.color).is_none() {
            bail!(
                "vsdx emit: TextXML: character row {ix}: color {} is not #RRGGBB",
                q(&cf.color)
            );
        }
        write_cell(&mut b, "Color", &escape_attr(&cf.color, b'\''));
    }
    if !cf.font.is_empty() {
        write_cell(&mut b, "Font", &escape_attr(&cf.font, b'\''));
    }
    match cf.strike.as_str() {
        "" => {}
        "on" => write_cell(&mut b, "Strikethru", ONE),
        "off" => write_cell(&mut b, "Strikethru", ZERO),
        strike => bail!(
            "vsdx emit: TextXML: character row {ix}: strikethru {} is not on, off or empty",
            q(strike)
        ),
    }
    Ok(b)
}

/// paraCells returns the cells of one Paragraph row ix in the order
/// HorzAlign, Bullet, BulletStr, IndLeft, IndRight, IndFirst, SpBefore,
/// SpAfter, SpLine.
pub(crate) fn para_cells(
    ix: i64,
    pf: &vsdx_text::ParaFormat,
) -> std::result::Result<String, gostd::Error> {
    let mut b = String::new();
    match pf.align.as_str() {
        "" => {}
        "left" => write_cell(&mut b, "HorzAlign", "0"),
        "center" => write_cell(&mut b, "HorzAlign", "1"),
        "right" => write_cell(&mut b, "HorzAlign", "2"),
        "justify" => write_cell(&mut b, "HorzAlign", "3"),
        align => bail!(
            "vsdx emit: TextXML: paragraph row {ix}: align {} is not left, center, right, justify or empty",
            q(align)
        ),
    }
    if pf.bullet {
        write_cell(&mut b, "Bullet", ONE);
    }
    if !pf.bullet_char.is_empty() {
        write_cell(&mut b, "BulletStr", &escape_attr(&pf.bullet_char, b'\''));
    }
    for (name, value) in [
        ("IndLeft", &pf.margin_left),
        ("IndRight", &pf.margin_right),
        ("IndFirst", &pf.indent),
        ("SpBefore", &pf.space_before),
        ("SpAfter", &pf.space_after),
    ] {
        if !value.is_empty() {
            write_cell(&mut b, name, &points_inches(ix, name, value)?);
        }
    }
    if !pf.line_height.is_empty() {
        write_cell(&mut b, "SpLine", &line_height_inches(ix, &pf.line_height)?);
    }
    Ok(b)
}

/// writeRow writes one Section row ix: self-closed when cells is empty,
/// otherwise a Row holding the cells.
pub(crate) fn write_row(b: &mut String, ix: i64, cells: &str) {
    let _ = if cells.is_empty() {
        write!(b, "<{ELEM_ROW} IX='{ix}'/>")
    } else {
        write!(b, "<{ELEM_ROW} IX='{ix}'>{cells}</{ELEM_ROW}>")
    };
}

/// pointsInches converts a point length (a bare number such as Size
/// "12" or a suffixed one such as "18pt") to its stored inches.
pub(crate) fn points_inches(
    ix: i64,
    cell: &str,
    value: &str,
) -> std::result::Result<String, gostd::Error> {
    match parse_float(value.strip_suffix("pt").unwrap_or(value), 64) {
        Ok(points) if points.is_finite() => {
            Ok(format_inches(points / vsdx_vsd::POINTS_PER_INCH as f64))
        }
        _ => bail!(
            "vsdx emit: TextXML: row {ix} cell {cell}: {} is not a point length",
            q(value)
        ),
    }
}

/// lineHeightInches converts a line height (a percentage such as
/// "120%", stored as the negative multiple -1.2, or points) to inches.
pub(crate) fn line_height_inches(
    ix: i64,
    value: &str,
) -> std::result::Result<String, gostd::Error> {
    let Some(before) = value.strip_suffix('%') else {
        return points_inches(ix, "SpLine", value);
    };
    match parse_float(before, 64) {
        Ok(percent) if percent.is_finite() => Ok(format_inches(-percent / 100.0)),
        _ => bail!(
            "vsdx emit: TextXML: row {ix} cell SpLine: {} is not a percentage or points",
            q(value)
        ),
    }
}
