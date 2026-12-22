use crate::*;
use ooxml_xmlscan::{escape_attr, escape_text};

/// CharFormat is the formatting of one Character row as the HTML shows
/// it, each "" when no sheet on the inheritance chain sets it: Bold,
/// Italic, Underline and Strike are "on" or "off"; Size in points
/// ("10.5"); Color "#RRGGBB"; Font the face name. Pos, Case, small caps
/// and the other Character cells are not shown (docs/vsdx-design.md,
/// decision f).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CharFormat {
    pub bold: String,
    pub italic: String,
    pub underline: String,
    pub strike: String,
    pub size: String,
    pub color: String,
    pub font: String,
}

/// ParaFormat is the formatting of one Paragraph row as the HTML shows
/// it: Align "left", "center", "right", "justify" ("" also for Visio's
/// force-justify 4, which HTML does not show); Bullet true for a
/// bulleted paragraph; MarginLeft, MarginRight and Indent in points
/// ("18pt"); SpaceBefore, SpaceAfter ("6pt") and LineHeight ("120%" or
/// "14pt").
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ParaFormat {
    pub align: String,
    pub bullet: bool,
    /// BulletStr as stored; "" when not stored
    pub bullet_char: String,
    pub margin_left: String,
    pub margin_right: String,
    pub indent: String,
    pub space_before: String,
    pub space_after: String,
    pub line_height: String,
    /// BulletOff is set only by text.set's writer, for a Bullet cell
    /// of 0 over an inherited bullet (html cannot state "no bullet";
    /// ruling B90). ParseHTML and the read model never set it, and
    /// Render ignores it.
    pub bullet_off: bool,
}

/// Formats gives the formats of the shape's rows by IX; a row it has no
/// entry for shows no formatting. A format holds the shape's effective
/// cells, whichever sheet owns the shown Text (rulings B78, B90): its
/// own cell, else its master shape's, so master rows under a shape's
/// own Text are shown (Visio unconfirmed). Each is shown where it
/// differs from the shape's text style chain, the one baseline: an
/// "off" (Bold "off") is shown only when the cell clears the bit and
/// the style sets it; a cell equal to the style's shows nothing (Visio
/// stores Style and Size on most rows); values only style sheets hold
/// are not shown. text.set reads html the same way: a field it leaves
/// out is the text style's. Built by model.formats (chunk M5).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Formats {
    pub char: std::collections::BTreeMap<i64, CharFormat>,
    pub para: std::collections::BTreeMap<i64, ParaFormat>,
}

/// Render writes b as HTML in the pptx text grammar's subset: <p>, and
/// <ul><li> for bulleted paragraphs; <b>, <i>, <u>, <s>; <span
/// style="..." data-color="..."> with font-weight:normal (and the other
/// "off" forms), font-size, color and font-family, in pptx's order and
/// separators (a colour is pptx's canonical form: data-color mirrors the
/// style's color:#RRGGBB); <br/>; a field
/// as <opaque data-ref="<shape>/field:<n>" data-kind="field"
/// data-text="cached text"></opaque> (n is 1-based in the shape). shape
/// is the shape's address. Text is escaped through xmlscan.EscapeText.
/// What read writes, a P2 text.set accepts unchanged. Chunk T2.
pub fn render(b: &Body, f: &Formats, shape: &str) -> String {
    if b.paras.is_empty() {
        return String::new();
    }
    let mut w = String::new();
    let (mut list, mut fields) = ("", 0);
    for p in &b.paras {
        let pf = para_format(f, p.pp);
        let (want, tag) = if pf.bullet { ("ul", "li") } else { ("", "p") };
        if want != list {
            if !list.is_empty() {
                w.push_str("</");
                w.push_str(list);
                w.push('>');
            }
            if !want.is_empty() {
                w.push('<');
                w.push_str(want);
                w.push('>');
            }
            list = want;
        }
        let mut sb = String::new();
        let n = write_para_styles(&mut sb, &pf);
        w.push('<');
        w.push_str(tag);
        if n > 0 {
            w.push_str(" style=\"");
            w.push_str(&escape_attr(&sb, b'"'));
            w.push('"');
        }
        if pf.bullet && !pf.bullet_char.is_empty() {
            w.push_str(" data-char=\"");
            w.push_str(&escape_attr(&pf.bullet_char, b'"'));
            w.push('"');
        }
        w.push('>');
        fields = render_runs(&mut w, &p.runs, f, shape, fields);
        w.push_str("</");
        w.push_str(tag);
        w.push('>');
    }
    if !list.is_empty() {
        w.push_str("</");
        w.push_str(list);
        w.push('>');
    }
    w
}

/// renderRuns writes one paragraph's runs, returning the field count
/// so far: adjacent text runs that show the same formatting are merged
/// (their boundary is not shown), a break and a field close the open
/// run, and a field shows as bare <opaque> however it is formatted.
pub(crate) fn render_runs(
    w: &mut String,
    runs: &[Run],
    f: &Formats,
    shape: &str,
    mut fields: i64,
) -> i64 {
    // The format of the open run, and whether it wrote a span.
    let mut open: Option<(CharFormat, bool)> = None;
    let finish = |w: &mut String, open: &mut Option<(CharFormat, bool)>| {
        let Some((cur, span)) = open.take() else {
            return;
        };
        if span {
            w.push_str("</span>");
        }
        if cur.strike == "on" {
            w.push_str("</s>");
        }
        if cur.underline == "on" {
            w.push_str("</u>");
        }
        if cur.italic == "on" {
            w.push_str("</i>");
        }
        if cur.bold == "on" {
            w.push_str("</b>");
        }
    };
    for r in runs {
        if r.br {
            finish(w, &mut open);
            w.push_str("<br/>");
            continue;
        }
        if r.field >= 0 {
            finish(w, &mut open);
            fields += 1;
            w.push_str("<opaque data-ref=\"");
            w.push_str(&escape_attr(&vsdx_vsd::field_id(shape, fields), b'"'));
            w.push_str("\" data-kind=\"field\" data-text=\"");
            w.push_str(&escape_attr(&r.text, b'"'));
            w.push_str("\"></opaque>");
            continue;
        }
        let cf = char_format(f, r.cp);
        if r.text.is_empty() && cf == CharFormat::default() {
            continue;
        }
        if open.as_ref().is_some_and(|(cur, _)| *cur == cf) {
            w.push_str(&escape_text(&r.text));
            continue;
        }
        finish(w, &mut open);
        if cf.bold == "on" {
            w.push_str("<b>");
        }
        if cf.italic == "on" {
            w.push_str("<i>");
        }
        if cf.underline == "on" {
            w.push_str("<u>");
        }
        if cf.strike == "on" {
            w.push_str("<s>");
        }
        let mut sb = String::new();
        let span = write_char_styles(&mut sb, &cf) > 0;
        if span {
            w.push_str("<span style=\"");
            w.push_str(&escape_attr(&sb, b'"'));
            w.push('"');
            if !cf.color.is_empty() {
                w.push_str(" data-color=\"");
                w.push_str(&escape_attr(&cf.color, b'"'));
                w.push('"');
            }
            w.push('>');
        }
        open = Some((cf, span));
        w.push_str(&escape_text(&r.text));
    }
    finish(w, &mut open);
    fields
}

/// charFormat returns the Character row in force for a run: row 0
/// before any cp marker (cp -1), as Visio does.
pub(crate) fn char_format(f: &Formats, cp: i64) -> CharFormat {
    f.char.get(&cp.max(0)).cloned().unwrap_or_default()
}

/// paraFormat returns the Paragraph row in force for a paragraph:
/// row 0 before any pp marker (pp -1), as Visio does.
pub(crate) fn para_format(f: &Formats, pp: i64) -> ParaFormat {
    f.para.get(&pp.max(0)).cloned().unwrap_or_default()
}

/// writeCharStyles writes cf's span declarations to sb in pptx's
/// order (the "off" forms, font-size, color, font-family), separated
/// by ";", and returns how many it wrote.
pub(crate) fn write_char_styles(sb: &mut String, cf: &CharFormat) -> i64 {
    let mut n = 0;
    if cf.bold == "off" {
        add_style(sb, &mut n, "font-weight", "normal");
    }
    if cf.italic == "off" {
        add_style(sb, &mut n, "font-style", "normal");
    }
    if cf.underline == "off" || cf.strike == "off" {
        add_style(sb, &mut n, "text-decoration", "none");
    }
    if !cf.size.is_empty() {
        add_style(sb, &mut n, "font-size", &format!("{}pt", cf.size));
    }
    if !cf.color.is_empty() {
        add_style(sb, &mut n, "color", &cf.color);
    }
    if !cf.font.is_empty() {
        add_style(
            sb,
            &mut n,
            "font-family",
            &format!("'{}'", css_str(&cf.font)),
        );
    }
    n
}

/// writeParaStyles writes pf's paragraph declarations to sb in pptx's
/// order (text-align, line-height, margin-top, margin-bottom,
/// margin-left, margin-right, text-indent), separated by ";", and
/// returns how many it wrote.
pub(crate) fn write_para_styles(sb: &mut String, pf: &ParaFormat) -> i64 {
    let mut n = 0;
    for (prop, value) in [
        ("text-align", &pf.align),
        ("line-height", &pf.line_height),
        ("margin-top", &pf.space_before),
        ("margin-bottom", &pf.space_after),
        ("margin-left", &pf.margin_left),
        ("margin-right", &pf.margin_right),
        ("text-indent", &pf.indent),
    ] {
        if !value.is_empty() {
            add_style(sb, &mut n, prop, value);
        }
    }
    n
}

/// cssStr escapes s for use inside a quoted CSS string, as pptx's
/// cssStr does: backslash and single quote, in that order.
pub(crate) fn css_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\'', "\\'")
}

/// add_style appends one declaration to sb, after a ";" unless it is
/// the first, and counts it in n.
fn add_style(sb: &mut String, n: &mut i64, prop: &str, value: &str) {
    if *n > 0 {
        sb.push(';');
    }
    sb.push_str(prop);
    sb.push(':');
    sb.push_str(value);
    *n += 1;
}
