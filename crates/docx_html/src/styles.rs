//! What the input path needs of the styles: the preview stylesheet, CSS
//! declaration parsing, inline run CSS and paragraph CSS.

use crate::*;
use gostd::strings::{fields_seq, trim_space};
use gostd::unicode;
use std::collections::BTreeMap;

/// CSS is the scoped preview stylesheet reads emit. Document input may carry
/// it in <head><style>; any other stylesheet is rejected.
pub const CSS: &str = ".docxdriver { font-family: Calibri, Arial, sans-serif; line-height: 1.2; color: #111; }\n.docxdriver p, .docxdriver h1, .docxdriver h2, .docxdriver h3, .docxdriver h4, .docxdriver h5, .docxdriver h6 { white-space: pre-wrap; tab-size: 4; min-height: 1em; }\n.docxdriver p { margin: 0 0 .6em; }\n.docxdriver table { border-collapse: collapse; max-width: 100%; }\n.docxdriver td, .docxdriver th { border: 1px solid #aaa; padding: .3em .5em; vertical-align: top; }\n.docxdriver img { max-width: 100%; }\n.docxdriver ins { color: #067a35; text-decoration: underline; }\n.docxdriver del { color: #b32323; text-decoration: line-through; }\n.docxdriver [data-format-change] { background: #fff1b8; }\n.docxdriver [data-field] { background: #f2f4f7; }\n.docxdriver ol, .docxdriver ul { padding-left: 2em; }\n.docxdriver li > p { margin-bottom: .25em; }\n.docxdriver [data-marker]::marker { content: attr(data-marker) \" \"; }\n.docxdriver aside { border-top: 1px solid #ddd; margin-top: 1em; font-size: .9em; }\n.docxdriver [data-break=\"page\"] { break-after: page; }\n.docxdriver [data-break=\"column\"] { break-after: column; }\n.docxdriver header, .docxdriver footer { color: #555; }\n";

/// ParseFontFamily validates a CSS font family: surrounding whitespace and
/// quotes are removed; the result is at most 127 bytes with no control
/// characters or ; < > { } \.
pub fn parse_font_family(value: &str) -> gostd::Result<FontFamily> {
    let value = trim_space(value).trim_matches(['\'', '"']);
    if value.len() > 127
        || value
            .chars()
            .any(|r| unicode::is_control(r) || ";<>{}\\".contains(r))
    {
        gostd::bail!("invalid font family");
    }
    Ok(value.to_string())
}

/// Decl is one CSS declaration.
pub type Decl = htmlx::StyleDecl;

/// Declarations parses an inline style; it forwards to htmlx.StyleDecls.
///
/// The older page-break-before is returned as break-before, where always
/// is page.
pub fn declarations(css: &str) -> gostd::Result<Vec<Decl>> {
    let mut decls = htmlx::style_decls(css)?;
    let named = decls.iter().any(|d| d.name == "break-before");
    let old = decls.iter().position(|d| d.name == "page-break-before");
    if let Some(i) = old {
        let mut d = decls.remove(i);
        if !named {
            d.name = "break-before".into();
            if d.value == "always" {
                d.value = "page".into();
            }
            let at = decls.partition_point(|o| o.name < d.name);
            decls.insert(at, d);
        }
    }
    Ok(decls)
}

/// signedPoints parses a CSS point value that may carry a leading minus.
pub(crate) fn signed_points(value: &str) -> gostd::Result<f64> {
    match trim_space(value).strip_prefix('-') {
        Some(v) => points(v).map(|p| -p),
        None => points(value),
    }
}

/// Points converts a CSS length in pt or px (or a bare 0) to points, within
/// 0..100000.
pub fn points(value: &str) -> gostd::Result<f64> {
    let value = trim_space(value);
    let (number, scale) = if let Some(number) = value.strip_suffix("pt") {
        (number, 1.0)
    } else if let Some(number) = value.strip_suffix("px") {
        (number, 0.75)
    } else if value == "0" {
        (value, 1.0)
    } else {
        gostd::bail!("lengths require pt or px");
    };
    let Some(n) = parse_f64(number) else {
        gostd::bail!("invalid CSS length");
    };
    let n = n * scale;
    if !n.is_finite() || !(0.0..=100000.0).contains(&n) {
        gostd::bail!("CSS length out of range");
    }
    Ok(n)
}

/// ApplyInlineCSS applies a run's inline style to fmt.
pub fn apply_inline_css(mut fmt: Fmt, css: &str) -> gostd::Result<Fmt> {
    for d in declarations(css)? {
        let value = d.value.as_str();
        match d.name.as_str() {
            "background-color" => fmt.highlight = some(highlight_from_css(value)?),
            "font-weight" => {
                fmt.resets |= 1;
                fmt.bold = match value {
                    "bold" | "bolder" | "600" | "700" | "800" | "900" => true,
                    "normal" | "400" => false,
                    _ => gostd::bail!("unsupported font-weight"),
                };
            }
            "font-style" => {
                fmt.resets |= 2;
                fmt.italic = match value {
                    "italic" | "oblique" => true,
                    "normal" => false,
                    _ => gostd::bail!("unsupported font-style"),
                };
            }
            "text-decoration" | "text-decoration-line" => {
                fmt.resets |= 4 | 8;
                (fmt.underline, fmt.strike) = (false, false);
                for w in fields_seq(value) {
                    match w {
                        "underline" => fmt.underline = true,
                        "line-through" => fmt.strike = true,
                        "none" => {}
                        _ => gostd::bail!("unsupported text-decoration"),
                    }
                }
            }
            "vertical-align" => {
                fmt.resets |= 16;
                fmt.vert_align = match value {
                    "super" => some(SUPERSCRIPT),
                    "sub" => some(SUBSCRIPT),
                    "baseline" => Opt::default(),
                    _ => gostd::bail!("unsupported vertical-align"),
                };
            }
            "color" => {
                let bare = value.len() == 6 && value.bytes().all(|c| c.is_ascii_hexdigit());
                let Some(hex) = value.strip_prefix('#').or(bare.then_some(value)) else {
                    gostd::bail!("colors require #RGB or #RRGGBB");
                };
                let hex = if hex.len() == 3 {
                    hex.chars().flat_map(|r| [r, r]).collect()
                } else {
                    hex.to_string()
                };
                match parse_hex_u32(&hex) {
                    Some(c) if hex.len() == 6 => fmt.color = some(c),
                    _ => gostd::bail!("invalid color"),
                }
            }
            "font-size" => {
                // A size is taken to the twip, the precision read shows a
                // stored one in ("11.3pt"); one that is not whole half
                // points is kept where the document holds it and refused
                // as a new value when written (build).
                let size = points(value)? * 20.0;
                if size.fract().abs() > 0.0001 || size < 10.0 {
                    gostd::bail!("font-size must be a positive multiple of .5pt");
                }
                // points bounds it: 10 to 2000000.
                fmt.font_size = some(size.round() as u32);
            }
            "font-family" => fmt.font_family = some(parse_font_family(value)?),
            "white-space" if matches!(value, "pre-wrap" | "normal" | "pre") => {}
            "white-space" => gostd::bail!("white-space must be pre-wrap, pre or normal"),
            name => gostd::bail!("unsupported inline CSS property {name}"),
        }
    }
    Ok(fmt)
}

/// lineTwips converts a line height n in units of 1/per of a w:line
/// count (240 for a multiple, 20 for points) to that count, reporting
/// false unless it is finite and within what read shows: 0 to the
/// largest unsigned 32-bit value.
pub(crate) fn line_twips(n: f64, per: f64) -> Option<i64> {
    if !n.is_finite() || n < 0.0 {
        return None;
    }
    let v = (n * per).round();
    (v <= f64::from(u32::MAX)).then_some(v as i64)
}

/// roundTwips converts points to twips by rounding points times twenty.
pub(crate) fn round_twips(points: f64) -> i64 {
    (points * 20.0).round() as i64
}

/// ParagraphProperties validates a paragraph's inline style and returns its
/// w:pPr children (alignment, page break, spacing, indentation) as XML, in the
/// Transitional names. Run properties in the style are accepted and left
/// to the paragraph's content.
pub fn paragraph_properties(css: &str) -> gostd::Result<String> {
    paragraph_properties_in(css, None)
}

/// ParagraphPropertiesIn is ParagraphProperties naming the margins
/// (w:ind's left and right) and the alignments left and right as side
/// maps their Transitional names (nil keeps them): the names a Strict
/// part takes are start and end (model.Side).
pub fn paragraph_properties_in(
    css: &str,
    side: Option<&dyn Fn(&str) -> String>,
) -> gostd::Result<String> {
    paragraph_properties_with(css, IndentChars::default(), side)
}

/// ParagraphPropertiesWith is ParagraphPropertiesIn with the paragraph's
/// character-unit indents ic (data-indent-chars) written into its w:ind
/// beside the lengths (indentCharsInto).
pub fn paragraph_properties_with(
    css: &str,
    ic: IndentChars,
    side: Option<&dyn Fn(&str) -> String>,
) -> gostd::Result<String> {
    // One message for every refusal: 0 is taken, so "positive" would
    // misstate the range.
    const BAD_LINE: &str = "line-height must be a number of lines or a length in pt, 0 or more, up to what a stored line height holds";
    let side = side.unwrap_or(&|s| s.to_string());
    let mut out = String::new();
    let mut spacing: BTreeMap<String, i64> = BTreeMap::new();
    let mut indent: BTreeMap<String, i64> = BTreeMap::new();
    let mut line_exact = false;
    let mut page_break = "";
    for d in declarations(css)? {
        let value = d.value.as_str();
        match d.name.as_str() {
            "text-align" if matches!(value, "left" | "right" | "center" | "justify") => {
                let value = if value == "justify" { "both" } else { value };
                out.push_str(&format!("<w:jc w:val=\"{}\"/>", side(value)));
            }
            "text-align" => gostd::bail!("text-align must be left, right, center or justify"),
            "margin-top" => {
                spacing.insert("before".to_string(), round_twips(points(value)?));
            }
            "margin-bottom" => {
                spacing.insert("after".to_string(), round_twips(points(value)?));
            }
            "margin-left" => {
                let p = signed_points(value)?;
                indent.insert(side("left"), round_twips(p));
            }
            "margin-right" => {
                let p = signed_points(value)?;
                indent.insert(side("right"), round_twips(p));
            }
            "text-indent" => {
                let p = signed_points(value)?;
                let offset = round_twips(p);
                indent.remove("firstLine");
                indent.remove("hanging");
                // A negative zero is a hanging indent of zero: read shows
                // w:hanging="0" as -0pt and w:firstLine="0" as 0pt.
                let (name, offset) = if offset < 0 || offset == 0 && p.is_sign_negative() {
                    ("hanging", -offset)
                } else {
                    ("firstLine", offset)
                };
                indent.insert(name.to_string(), offset);
            }
            "line-height" => {
                // Every height read shows is taken back: a w:line of 0 to
                // the largest unsigned 32-bit count, as a multiple of 240
                // under the auto rule or in points under another.
                let (number, exact) = match value.strip_suffix("pt") {
                    Some(number) => (number, true),
                    None => (value, false),
                };
                let per = if exact { 20.0 } else { 240.0 };
                let Some(line) = parse_f64(number).and_then(|n| line_twips(n, per)) else {
                    gostd::bail!("{BAD_LINE}");
                };
                spacing.insert("line".to_string(), line);
                line_exact = exact;
            }
            "break-before" => {
                page_break = match value {
                    "page" => "<w:pageBreakBefore/>",
                    "auto" => "<w:pageBreakBefore w:val=\"0\"/>",
                    _ => gostd::bail!("break-before must be page or auto"),
                };
            }
            "color"
            | "font-size"
            | "font-family"
            | "font-weight"
            | "font-style"
            | "text-decoration"
            | "text-decoration-line"
            | "vertical-align" => {}
            "white-space" if matches!(value, "pre-wrap" | "normal" | "pre") => {}
            "white-space" => gostd::bail!("white-space must be pre-wrap, pre or normal"),
            name => gostd::bail!("unsupported paragraph CSS property {name}"),
        }
    }
    out.push_str(page_break);
    indent_chars_into(&mut indent, ic, side);
    for (tag, values) in [("spacing", &spacing), ("ind", &indent)] {
        if values.is_empty() {
            continue;
        }
        out.push_str("<w:");
        out.push_str(tag);
        for (k, v) in values {
            out.push_str(&format!(" w:{k}=\"{v}\""));
            if tag == "spacing" && k == "line" && line_exact {
                out.push_str(" w:lineRule=\"exact\"");
            }
        }
        out.push_str("/>");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_height_range() {
        for (css, want) in [
            ("line-height:0", r#"<w:spacing w:line="0"/>"#),
            (
                "line-height:0pt",
                r#"<w:spacing w:line="0" w:lineRule="exact"/>"#,
            ),
            ("line-height:1.5", r#"<w:spacing w:line="360"/>"#),
            (
                "line-height:12pt",
                r#"<w:spacing w:line="240" w:lineRule="exact"/>"#,
            ),
        ] {
            assert_eq!(paragraph_properties(css).expect(css), want);
        }
        for value in ["200%", "-1", "-1pt", "pt", "abc", "1e300", "2em"] {
            let err = paragraph_properties(&format!("line-height:{value}")).expect_err(value);
            assert!(
                err.to_string().starts_with(
                    "line-height must be a number of lines or a length in pt, 0 or more"
                ),
                "{value}: {err}"
            );
        }
    }

    #[test]
    fn indents_and_sides() {
        assert_eq!(
            paragraph_properties("text-indent:-0pt").expect("parses"),
            r#"<w:ind w:hanging="0"/>"#
        );
        assert_eq!(
            paragraph_properties("text-indent:0").expect("parses"),
            r#"<w:ind w:firstLine="0"/>"#
        );
        let strict = |s: &str| s.replace("left", "start").replace("right", "end");
        let ic = IndentChars {
            left: some(150),
            first_line: some(-50),
            ..IndentChars::default()
        };
        assert_eq!(
            paragraph_properties_with("text-align:right;margin-right:1pt", ic, Some(&strict))
                .expect("parses"),
            r#"<w:jc w:val="end"/><w:ind w:end="20" w:hangingChars="50" w:startChars="150"/>"#
        );
    }

    #[test]
    fn lengths() {
        assert_eq!(points(" 8px ").expect("parses"), 6.0);
        assert!(signed_points("-1.5pt").is_ok_and(|p| p == -1.5));
        for bad in [
            "1", "xpt", "-1pt", "100001pt", "nanpt", "infpt", "1e999pt", "0x1pt",
        ] {
            assert!(points(bad).is_err(), "{bad}");
        }
    }
}
