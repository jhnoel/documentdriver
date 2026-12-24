use crate::*;
use gostd::fmt::{U, q};
use gostd::strings::trim_space;
use gostd::unicode::utf8::decode_rune;
use gostd::{bail, errorf};
use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
use std::rc::Rc;

/// ParseHTML reads the HTML of a text.set or object.add (the grammar
/// Render writes, through htmlx.ParseHTML in strict mode and
/// htmlx.StyleDecls) into a body and the formats its runs and paragraphs
/// set, one Character row per distinct CharFormat and one Paragraph row
/// per distinct ParaFormat, numbered from 0 in first use; Terminated is
/// true (Visio ends text with a line feed). A field placeholder is kept
/// by its data-ref. A span's data-color is a colour ([`cli::hex_color`]) and, with color present, must name the same colour
/// as it; alone it sets the colour. Anything else outside the grammar is
/// an error naming the element or attribute. Render(ParseHTML(h)) == h
/// for every h Render writes. Chunk K5, amended by TXF.
pub fn parse_html(h: &str) -> std::result::Result<(Body, Formats), gostd::Error> {
    let root = htmlx::parse_html(
        h,
        &htmlx::Options {
            strict: true,
            self_closing: BTreeMap::from([("opaque".to_string(), true)]),
            ..htmlx::Options::default()
        },
    )
    .map_err(|err| errorf!(wrap err; "text: {err}"))?;
    let kids = &root.kids;
    let block = kids.iter().any(|k| matches!(k.tag.as_ref(), "p" | "ul"));
    if !block {
        if kids.is_empty() {
            return Ok((
                Body {
                    terminated: true,
                    ..Body::default()
                },
                Formats::default(),
            ));
        }
        let runs = walk_inline(kids, &CharFormat::default())?;
        return Ok(build_body(&[ParaTmp {
            runs,
            ..ParaTmp::default()
        }]));
    }
    let mut paras = Vec::new();
    for k in kids.iter() {
        match k.tag.as_ref() {
            "" => {
                if !trim_space(&k.text).is_empty() {
                    bail!("text: text beside block elements; put it in a <p>");
                }
            }
            "p" => paras.push(parse_para(k, false)?),
            "ul" => {
                check_attrs(k, &[])?;
                let mut n = 0;
                for li in k.kids.iter() {
                    let tag = &li.tag;
                    if tag.is_empty() {
                        if !trim_space(&li.text).is_empty() {
                            bail!("text: text directly in <ul>; put it in an <li>");
                        }
                        continue;
                    }
                    if tag != "li" {
                        bail!("text: <{tag}> in <ul>: only <li> is allowed");
                    }
                    paras.push(parse_para(li, true)?);
                    n += 1;
                }
                if n == 0 {
                    bail!("text: empty <ul>");
                }
            }
            tag => bail!("text: element <{tag}> is not in the text grammar"),
        }
    }
    Ok(build_body(&paras))
}

/// paraTmp is one parsed paragraph before its rows are assigned: its
/// paragraph format and its runs with the character format in force.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ParaTmp {
    pub(crate) fmt: ParaFormat,
    pub(crate) runs: Vec<RunTmp>,
}

/// runTmp is one parsed run before its Character row is assigned.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RunTmp {
    pub(crate) fmt: CharFormat,
    pub(crate) run: Run,
}

/// parsePara reads a <p> (list false) or an <li> in a <ul> (list true).
pub(crate) fn parse_para(
    n: &htmlx::Node,
    list: bool,
) -> std::result::Result<ParaTmp, gostd::Error> {
    let mut out = ParaTmp::default();
    check_attrs(
        n,
        if list {
            &["style", "data-char"]
        } else {
            &["style"]
        },
    )?;
    if let Some(v) = n.attr("style") {
        let decls = htmlx::style_decls(v)
            .map_err(|err| errorf!(wrap err; "text: <{}> style: {err}", n.tag))?;
        for d in &decls {
            para_decl(&mut out.fmt, d)?;
        }
    }
    if list {
        out.fmt.bullet = true;
        if let Some(v) = n.attr("data-char") {
            if v.is_empty() {
                bail!("text: empty data-char on <li>");
            }
            out.fmt.bullet_char = v.to_string();
        }
    }
    out.runs = walk_inline(&n.kids, &CharFormat::default())?;
    Ok(out)
}

/// paraDecl applies one paragraph style declaration to f.
pub(crate) fn para_decl(
    f: &mut ParaFormat,
    d: &htmlx::StyleDecl,
) -> std::result::Result<(), gostd::Error> {
    let v = &d.value;
    match d.name.as_str() {
        "text-align" => match v.as_str() {
            "left" | "center" | "right" | "justify" => f.align = v.clone(),
            _ => bail!("text: text-align:{v}: want left, center, right or justify"),
        },
        "line-height" => {
            if htmlx::measure(v, "pt", false).is_none() && htmlx::measure(v, "%", false).is_none() {
                bail!("text: line-height:{v}: want points (14pt) or a percentage (120%)");
            }
            f.line_height = v.clone();
        }
        "margin-top" => {
            if htmlx::measure(v, "pt", false).is_none() {
                bail!("text: margin-top:{v}: want points, such as 6pt");
            }
            f.space_before = v.clone();
        }
        "margin-bottom" => {
            if htmlx::measure(v, "pt", false).is_none() {
                bail!("text: margin-bottom:{v}: want points, such as 3pt");
            }
            f.space_after = v.clone();
        }
        "margin-left" => {
            if htmlx::measure(v, "pt", false).is_none() {
                bail!("text: margin-left:{v}: want points, such as 18pt");
            }
            f.margin_left = v.clone();
        }
        "margin-right" => {
            if htmlx::measure(v, "pt", false).is_none() {
                bail!("text: margin-right:{v}: want points, such as 9pt");
            }
            f.margin_right = v.clone();
        }
        "text-indent" => {
            if htmlx::measure(v, "pt", true).is_none() {
                bail!("text: text-indent:{v}: want points, such as -18pt");
            }
            f.indent = v.clone();
        }
        name if CHAR_DECLS.contains(&name) => bail!(
            "text: paragraph style property {name} is not in the text grammar: put it on a <span> in the paragraph"
        ),
        name => bail!("text: paragraph style property {name} is not in the text grammar"),
    }
    Ok(())
}

/// walkInline reads inline content under the character format ctx.
pub(crate) fn walk_inline(
    kids: &[Rc<htmlx::Node>],
    ctx: &CharFormat,
) -> std::result::Result<Vec<RunTmp>, gostd::Error> {
    let mut out = Vec::new();
    for k in kids {
        match k.tag.as_ref() {
            "" => {
                let text = &k.text;
                check_storable(text)?;
                append_text(&mut out, ctx, text);
            }
            "br" => {
                check_attrs(k, &[])?;
                out.push(RunTmp {
                    fmt: ctx.clone(),
                    run: Run {
                        br: true,
                        field: -1,
                        ..Run::default()
                    },
                });
            }
            "opaque" => {
                let run = field_run(k)?;
                out.push(RunTmp {
                    fmt: ctx.clone(),
                    run,
                });
            }
            "b" | "i" | "u" | "s" | "span" => {
                let next = inline_format(k, ctx)?;
                let kids = &k.kids;
                if kids.is_empty() {
                    if next != CharFormat::default() {
                        out.push(RunTmp {
                            fmt: next,
                            run: Run {
                                field: -1,
                                ..Run::default()
                            },
                        });
                    }
                    continue;
                }
                out.extend(walk_inline(kids, &next)?);
            }
            tag => bail!("text: element <{tag}> is not in the text grammar"),
        }
    }
    Ok(out)
}

/// inlineFormat returns ctx with the formatting of element n added.
pub(crate) fn inline_format(
    n: &htmlx::Node,
    ctx: &CharFormat,
) -> std::result::Result<CharFormat, gostd::Error> {
    let mut f = ctx.clone();
    let tag = &n.tag;
    let (field, off) = match tag.as_ref() {
        "b" => (&mut f.bold, "normal"),
        "i" => (&mut f.italic, "normal"),
        "u" => (&mut f.underline, "none"),
        "s" => (&mut f.strike, "none"),
        "span" => {
            check_attrs(n, &["style", "data-color"])?;
            if let Some(v) = n.attr("style") {
                let decls = htmlx::style_decls(v)
                    .map_err(|err| errorf!(wrap err; "text: <span> style: {err}"))?;
                for d in &decls {
                    char_decl(&mut f, d)?;
                }
            }
            if let Some(v) = n.attr("data-color") {
                let Some(hex) = cli::hex_color(v) else {
                    bail!(
                        "text: data-color:{v}: want #RRGGBB; Visio text has no theme colour references"
                    );
                };
                if !f.color.is_empty() && f.color != hex {
                    bail!(
                        "text: data-color:{v} and the colour in force {} disagree; the two must name the same colour",
                        f.color
                    );
                }
                f.color = hex;
            }
            return Ok(f);
        }
        _ => bail!("text: element <{tag}> is not in the text grammar"),
    };
    check_attrs(n, &[])?;
    if field == "off" {
        bail!("text: <{tag}> inside a span that sets it {off}");
    }
    *field = "on".to_string();
    Ok(f)
}

/// charDecls names the style properties char_decl takes.
const CHAR_DECLS: &[&str] = &[
    "font-weight",
    "font-style",
    "text-decoration",
    "font-size",
    "color",
    "font-family",
];

/// cssFontWords are the unquoted font-family values that name no font: the
/// generic families and the keywords every property takes.
const CSS_FONT_WORDS: &[&str] = &[
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "math",
    "emoji",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "inherit",
    "initial",
    "unset",
    "revert",
    "revert-layer",
    "default",
];

/// fontName reads a font-family value: one name, quoted as read shows it
/// or, when it is a letter and then letters, digits, spaces, hyphens and
/// underscores, without quotes. A list of names and a word that names no
/// font (serif, inherit) are refused.
fn font_name(v: &str) -> std::result::Result<String, gostd::Error> {
    if v.starts_with(['\'', '"']) {
        return htmlx::quoted_name(v);
    }
    let first = |c: char| c.is_ascii_alphabetic() || !c.is_ascii();
    let plain = v.starts_with(first)
        && v.chars()
            .all(|c| first(c) || c.is_ascii_digit() || matches!(c, ' ' | '-' | '_'))
        && !CSS_FONT_WORDS.contains(&v.to_ascii_lowercase().as_str());
    if !plain {
        bail!("want the name of one font, such as 'Calibri'");
    }
    Ok(v.into())
}

/// switch turns a format on or off, as the style declaration d says; one
/// already set the other way by the same style or an enclosing element is
/// refused.
fn switch(
    format: &mut String,
    on: bool,
    d: &htmlx::StyleDecl,
) -> std::result::Result<(), gostd::Error> {
    let (want, other) = if on { ("on", "off") } else { ("off", "on") };
    if format == other {
        bail!(
            "text: {}:{} contradicts an enclosing element",
            d.name,
            d.value
        );
    }
    *format = want.into();
    Ok(())
}

/// charDecl applies one span style declaration to f.
pub(crate) fn char_decl(
    f: &mut CharFormat,
    d: &htmlx::StyleDecl,
) -> std::result::Result<(), gostd::Error> {
    let v = &d.value;
    match d.name.as_str() {
        "font-weight" => {
            let on = match v.as_str() {
                "bold" | "700" => true,
                "normal" | "400" => false,
                _ => bail!("text: font-weight:{v}: want bold or normal"),
            };
            switch(&mut f.bold, on, d)?;
        }
        "font-style" => {
            let on = match v.as_str() {
                "italic" => true,
                "normal" => false,
                _ => bail!("text: font-style:{v}: want italic or normal"),
            };
            switch(&mut f.italic, on, d)?;
        }
        "text-decoration" => {
            if v == "none" {
                switch(&mut f.underline, false, d)?;
                switch(&mut f.strike, false, d)?;
                return Ok(());
            }
            for line in v.split_ascii_whitespace() {
                match line {
                    "underline" => switch(&mut f.underline, true, d)?,
                    "line-through" => switch(&mut f.strike, true, d)?,
                    _ => bail!("text: text-decoration:{v}: want underline, line-through or none"),
                }
            }
        }
        "font-size" => {
            let Some(pt) = htmlx::measure(v, "pt", false) else {
                bail!("text: font-size:{v}: want points, such as 12pt");
            };
            if pt < 1.0 {
                bail!("text: font-size:{v}: font-size below 1pt: Visio's minimum");
            }
            let size = v.strip_suffix("pt").unwrap_or(v);
            if !f.size.is_empty() && f.size != size {
                bail!("text: font-size:{v} contradicts an enclosing {}pt", f.size);
            }
            f.size = size.to_string();
        }
        "color" => {
            let Some(hex) = cli::hex_color(v) else {
                bail!("text: color:{v}: want #RRGGBB");
            };
            if !f.color.is_empty() && f.color != hex {
                bail!("text: color:{v} contradicts an enclosing {}", f.color);
            }
            f.color = hex;
        }
        "font-family" => {
            let font =
                font_name(v).map_err(|err| errorf!(wrap err; "text: font-family:{v}: {err}"))?;
            if !f.font.is_empty() && f.font != font {
                bail!("text: font-family contradicts an enclosing one");
            }
            f.font = font;
        }
        name => bail!("text: <span> style property {name} is not in the text grammar"),
    }
    Ok(())
}

/// fieldRun reads an <opaque> field placeholder into a field run with
/// Ref set to its data-ref as written and Field -1: the writing op
/// checks the ref's shape part and maps its number to the N-th fld
/// (the K5F ruling: the N-1 remap is wrong).
pub(crate) fn field_run(n: &htmlx::Node) -> std::result::Result<Run, gostd::Error> {
    check_attrs(n, &["data-ref", "data-kind", "data-text"])?;
    let Some(ref_) = n.attr("data-ref") else {
        bail!("text: <opaque> needs data-ref");
    };
    if !vsdx_vsd::parse(ref_).is_ok_and(|addr| addr.kind == vsdx_vsd::KIND_FIELD) {
        bail!(
            "text: data-ref={} on <opaque>: want a field address",
            q(ref_)
        );
    }
    if let Some(kind) = n.attr("data-kind")
        && kind != "field"
    {
        bail!("text: data-kind={} on <opaque>: want field", q(kind));
    }
    if !n.kids.is_empty() {
        bail!("text: <opaque> takes no content");
    }
    let text = n.attr("data-text").unwrap_or_default();
    check_storable(text)?;
    Ok(Run {
        text: text.to_string(),
        field: -1,
        ref_: ref_.to_string(),
        ..Run::default()
    })
}

/// appendText appends s as a text run under f, merging it into a
/// preceding text run of the same format.
pub(crate) fn append_text(out: &mut Vec<RunTmp>, f: &CharFormat, s: &str) {
    if s.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut()
        && !last.run.br
        && last.run.field < 0
        && last.run.ref_.is_empty()
        && last.fmt == *f
    {
        last.run.text.push_str(s);
        return;
    }
    out.push(RunTmp {
        fmt: f.clone(),
        run: Run {
            text: s.to_string(),
            field: -1,
            ..Run::default()
        },
    });
}

/// checkAttrs refuses every attribute of n outside allowed, naming it.
pub(crate) fn check_attrs(
    n: &htmlx::Node,
    allowed: &[&str],
) -> std::result::Result<(), gostd::Error> {
    for a in n.attrs.iter() {
        if !allowed.contains(&a.name.as_ref()) {
            bail!(
                "text: attribute {} on <{}> is not in the text grammar",
                a.name,
                n.tag
            );
        }
        check_storable(&a.value)?;
    }
    Ok(())
}

/// checkStorable refuses a character XML cannot store
/// (xmlscan.InvalidCharAt), naming the first.
pub(crate) fn check_storable(s: &str) -> std::result::Result<(), gostd::Error> {
    if let Ok(i) = usize::try_from(ooxml_xmlscan::invalid_char_at(s)) {
        let (c, _) = decode_rune(&s.as_bytes()[i..]);
        bail!("text: character {} cannot be stored in XML", U(c));
    }
    Ok(())
}

/// buildBody assigns one Character row per distinct character format
/// and one Paragraph row per distinct paragraph format, numbered from
/// 0 in first use: when unformatted and formatted formats both occur,
/// the empty format is row 0 and the formatted rows follow it.
pub(crate) fn build_body(paras: &[ParaTmp]) -> (Body, Formats) {
    if paras.is_empty() {
        return (
            Body {
                terminated: true,
                ..Body::default()
            },
            Formats::default(),
        );
    }
    let mut chars = Rows::new(paras.iter().flat_map(|p| p.runs.iter().map(|r| &r.fmt)));
    let mut para_rows = Rows::new(paras.iter().map(|p| &p.fmt));
    let mut body = Body {
        terminated: true,
        paras: Vec::with_capacity(paras.len()),
    };
    for p in paras {
        body.paras.push(Para {
            pp: para_rows.row(&p.fmt),
            runs: p
                .runs
                .iter()
                .map(|r| Run {
                    cp: chars.row(&r.fmt),
                    ..r.run.clone()
                })
                .collect(),
        });
    }
    (
        body,
        Formats {
            char: chars.formats(),
            para: para_rows.formats(),
        },
    )
}

/// Rows numbers distinct formats from 0 in first use, the empty format
/// first when both empty and set formats occur.
struct Rows<'a, F> {
    index: HashMap<&'a F, i64>,
}

impl<'a, F: Clone + Default + Eq + Hash> Rows<'a, F> {
    /// new prepares the rows of all, the formats that will be numbered.
    fn new(all: impl Iterator<Item = &'a F>) -> Rows<'a, F> {
        let none = F::default();
        let (mut empty, mut formatted) = (None, false);
        for f in all {
            if *f == none {
                empty = Some(f);
            } else {
                formatted = true;
            }
        }
        let mut index = HashMap::new();
        if let (Some(f), true) = (empty, formatted) {
            index.insert(f, 0);
        }
        Rows { index }
    }

    /// row returns the row of f, a new one on its first use.
    fn row(&mut self, f: &'a F) -> i64 {
        let next = self.index.len() as i64;
        *self.index.entry(f).or_insert(next)
    }

    /// formats returns the formats by row.
    fn formats(self) -> BTreeMap<i64, F> {
        self.index
            .into_iter()
            .map(|(f, i)| (i, f.clone()))
            .collect()
    }
}
