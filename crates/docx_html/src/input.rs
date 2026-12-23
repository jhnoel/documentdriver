//! The HTML5 input path: the supported subset of the parsed HTML is
//! lowered into a private markup dialect, as a stream of structured events
//! that the dialect state machine (parse.rs) consumes directly; nothing is
//! serialised except note bodies, whose canonical markup is data
//! (AtomObject.inner).

use crate::*;
use gostd::strings::trim_space;
use gostd::{ErrorValue, unicode};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::LazyLock;

/// LatexToOMML converts an equation's LaTeX to Office Math: an m:oMath, or
/// for a block equation one m:oMathPara of m:oMath elements, with the m
/// prefix declared on the root (the merge of consecutive block equations
/// relies on that shape). math.LaTeXToOMML is the converter callers pass;
/// tests may pass stubs, or none. Equations are LaTeX only: MathML is refused.
pub type LatexToOMML<'a> = Option<&'a dyn Fn(&str, bool) -> gostd::Result<String>>;

gostd::sentinel! {
    pub(crate) fn err_no_equations = "equation support is not configured"
}

/// evKind is the kind of a dialect event.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum EvKind {
    #[default]
    Text,
    Open,
    Close,
}

/// ev is one token of the dialect: text, an open tag (selfClosing for
/// <br/>, <image/>, <comment-start/>, <section/>) or a close tag.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ev {
    pub(crate) kind: EvKind,
    pub(crate) name: String,
    pub(crate) attrs: Vec<TagAttr>,
    pub(crate) self_closing: bool,
    pub(crate) text: String,
    /// an equation's Office Math, carried to the atom
    pub(crate) omml: String,
    /// an equation's or placeholder's data-ref, carried to the atom
    pub(crate) ref_: String,
    /// a placeholder's text content, carried to the atom
    pub(crate) content: String,
    /// the src of an <img> placeholder, carried to the atom
    pub(crate) src: String,
    /// the placeholder is an <img> (or <image>), carried to the atom
    pub(crate) img: bool,
}

/// textEv returns a text event holding s.
pub(crate) fn text_ev(s: impl Into<String>) -> Ev {
    Ev {
        kind: EvKind::Text,
        text: s.into(),
        ..Ev::default()
    }
}

/// openEv returns an open event for name with attributes attrs.
pub(crate) fn open_ev(name: &str, attrs: Vec<TagAttr>) -> Ev {
    Ev {
        kind: EvKind::Open,
        name: name.to_string(),
        attrs,
        ..Ev::default()
    }
}

/// closeEv returns a close event for name.
pub(crate) fn close_ev(name: &str) -> Ev {
    Ev {
        kind: EvKind::Close,
        name: name.to_string(),
        ..Ev::default()
    }
}

/// emptyEv returns a self-closing open event for name with attributes attrs.
pub(crate) fn empty_ev(name: &str, attrs: Vec<TagAttr>) -> Ev {
    Ev {
        self_closing: true,
        ..open_ev(name, attrs)
    }
}

/// valued returns a tag attribute named name with value value.
pub(crate) fn valued(name: &str, value: impl Into<String>) -> TagAttr {
    TagAttr {
        name: name.to_string(),
        value: some(value.into()),
    }
}

/// bare returns a tag attribute named name without a value.
fn bare(name: &str) -> TagAttr {
    TagAttr {
        name: name.to_string(),
        value: Opt::default(),
    }
}

/// emptyMarkers are the elements whose <name/> form is empty, accepted on
/// input only: the parser applies the rule to tags.
pub(crate) static EMPTY_MARKERS: LazyLock<BTreeMap<String, bool>> = LazyLock::new(|| {
    [
        "image",
        "header",
        "footer",
        "section",
        "page-number",
        "page-count",
    ]
    .map(|name| (name.to_string(), true))
    .into()
});

/// parseHTML is the front of normalize: the document/fragment decision and
/// the HTML5 parse. Document HTML (create) may hold read's <aside
/// data-notes>; elsewhere <aside> stays an unsupported element.
pub(crate) fn parse_html(input: &str, document_html: bool) -> gostd::Result<Rc<htmlx::Node>> {
    let opts = htmlx::Options {
        document: document(input),
        self_closing: EMPTY_MARKERS.clone(),
        strict: true,
        aside: document_html,
        ..Default::default()
    };
    htmlx::parse_html(input, &opts).map_err(|err| html_error(input, err))
}

/// syntax_error is what stops the HTML parse of input, a fragment, and the
/// byte offset of the character at which it stopped; None for input that
/// parses or is refused for what it holds.
pub fn syntax_error(input: &str) -> Option<(gostd::Error, usize)> {
    let opts = htmlx::Options {
        strict: true,
        ..Default::default()
    };
    let err = htmlx::parse_html(input, &opts).err()?;
    let at = err.with_as(|e: &htmlx::SyntaxError| stopped_at(input, e))?;
    Some((html_error(input, err), at))
}

/// stopped_at is the offset in input of the last character the parser read
/// before error e.
fn stopped_at(input: &str, e: &htmlx::SyntaxError) -> usize {
    let end = usize::try_from(e.offset).unwrap_or(0).min(input.len());
    let mut read = input.as_bytes()[..end].iter();
    // The start of the character the last byte read is in.
    read.rposition(|b| b & 0xC0 != 0x80).unwrap_or(0)
}

/// document reports whether input is a whole HTML document (it opens with
/// a doctype or <html>) rather than a fragment.
pub(crate) fn document(input: &str) -> bool {
    let full = input.trim_start_matches(unicode::is_space).as_bytes();
    let opens = |tag: &str| {
        full.get(..tag.len())
            .is_some_and(|b| b.eq_ignore_ascii_case(tag.as_bytes()))
    };
    opens("<!doctype") || opens("<html")
}

gostd::sentinel! {
    /// errMathML replaces the parser's rejection of <math>.
    pub(crate) fn err_math_ml = "MathML is not supported: write an equation as <equation display=\"inline\">LaTeX</equation> (or display=\"block\")"
}

/// htmlError names a tokenizer error and says where in input it is, line and
/// column from 1, columns in characters; unsupported
/// constructs keep their own message, except <math>, which points at
/// <equation>.
pub(crate) fn html_error(input: &str, err: gostd::Error) -> gostd::Error {
    if let Some(at) = err.with_as(htmlx::SyntaxError::clone) {
        let before = &input.as_bytes()[..stopped_at(input, &at)];
        let line = 1 + before.iter().filter(|b| **b == b'\n').count();
        let in_line = before.rsplit(|b| *b == b'\n').next().unwrap_or(before);
        let column = 1 + in_line.iter().filter(|b| **b & 0xC0 != 0x80).count();
        let code = at.code;
        return gostd::errorf!("invalid HTML: {code} at line {line}, column {column}");
    }
    if err.with_as(|u: &htmlx::UnsupportedError| u.msg == "unsupported HTML element <math>")
        == Some(true)
    {
        return err_math_ml();
    }
    let named = err.with_as(|u: &htmlx::UnsupportedError| {
        let u = u.msg.strip_suffix('>')?;
        if let Some(name) = u.strip_prefix("unsupported HTML element <") {
            return Some(unknown_element(name));
        }
        let (attr, name) = u
            .strip_prefix("unknown HTML attribute ")?
            .split_once(" on <")?;
        Some(unknown_attribute(name, attr))
    });
    named.flatten().unwrap_or(err)
}

/// lowerHTML parses and lowers input into dialect events (input.rs
/// normalize); document enables sections, headers and footers.
pub(crate) fn lower_html(
    input: &str,
    document: bool,
    eq: LatexToOMML<'_>,
) -> gostd::Result<Vec<Ev>> {
    let root = parse_html(input, document)?;
    if &*root.tag == "html" {
        check_attrs(&root, document)?;
    }
    Lower {
        document,
        eq,
        ..Lower::default()
    }
    .children(&root, false)
}

/// List is an open <ol> or <ul> as its paragraphs carry it.
#[derive(Clone, Debug, Default)]
pub(crate) struct List {
    pub(crate) id: i64,
    /// parent is the id of the list whose item holds this one, 0 for none.
    pub(crate) parent: i64,
    pub(crate) level: i64,
    pub(crate) format: String,
    pub(crate) start: u32,
    /// startSet: the start attribute was given (a list continuing an
    /// earlier one of its data-list checks it).
    pub(crate) start_set: bool,
    /// key is the data-list value, absent when not given.
    pub(crate) key: Opt<String>,
    /// levelText is the data-level-text value, absent when not given.
    pub(crate) level_text: Opt<String>,
}

/// Lower is the state of a lowering: its open lists and what the input is.
#[derive(Default)]
pub(crate) struct Lower<'a> {
    pub(crate) next_list: i64,
    pub(crate) lists: Vec<List>,
    pub(crate) document: bool,
    pub(crate) eq: LatexToOMML<'a>,
    /// inNotes is set while an <aside data-notes> is lowered.
    pub(crate) in_notes: bool,
    /// planNotes lowers a plan paragraph's notes in read's form
    /// (plan_notes.go): a <sup data-note> without data-ref is a reference
    /// to a note of the value's <aside data-notes>.
    pub(crate) plan_notes: bool,
}

/// tag_of is the element name of n, "" for a text node.
pub(crate) fn tag_of(n: &htmlx::Node) -> String {
    n.tag.to_string()
}

/// kids are the children of n.
pub(crate) fn kids(n: &htmlx::Node) -> Vec<Rc<htmlx::Node>> {
    n.kids.clone()
}

/// is_blank_text reports whether the text of node n is only whitespace.
pub(crate) fn is_blank_text(n: &htmlx::Node) -> bool {
    n.text.chars().all(unicode::is_space)
}

/// hasAttr reports whether node n carries attribute name.
pub(crate) fn has_attr(n: &htmlx::Node, name: &str) -> bool {
    n.attrs.iter().any(|a| a.name == name)
}

/// attrs maps the attributes of n named in pairs (from, to), in pair order.
pub(crate) fn attrs(n: &htmlx::Node, pairs: &[(&str, &str)]) -> Vec<TagAttr> {
    pairs
        .iter()
        .filter_map(|(from, to)| n.attr(from).map(|v| valued(to, v)))
        .collect()
}

/// oneOf reports whether s equals any element of set.
pub(crate) fn one_of(s: &str, set: &[&str]) -> bool {
    set.contains(&s)
}

pub(crate) static TABLE_FORMATTING_ATTRS: &[&str] = &[
    "style",
    "class",
    "width",
    "height",
    "border",
    "cellpadding",
    "cellspacing",
    "align",
    "valign",
    "bgcolor",
    "rules",
    "frame",
    "background",
];

/// is_cell_padding reports whether attribute attr of element tag is a
/// table's default cell padding.
pub(crate) fn is_cell_padding(tag: &str, attr: &str) -> bool {
    tag == "table" && attr == "cellpadding"
}

/// cell_padding_css is table n's cellpadding, a number of CSS pixels, as the
/// style that says the same, "" for none.
fn cell_padding_css(n: &htmlx::Node) -> gostd::Result<String> {
    let Some(v) = n.attr("cellpadding").filter(|_| &n.tag[..] == "table") else {
        return Ok(String::new());
    };
    let v = v.trim();
    if v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()) {
        return Err(fault(
            "@cellpadding",
            format!("cellpadding is a number of CSS pixels, as in \"4\", not {v:?}"),
        ));
    }
    Ok(format!("padding:{v}px;"))
}

/// checkAttrs refuses the attributes n may not carry. In document HTML
/// (create) a table, row or cell may carry the style read writes for it,
/// which the table lowering stores (build.TableCSS); elsewhere tables are
/// formatted by their operations.
pub(crate) fn check_attrs(n: &htmlx::Node, document: bool) -> gostd::Result<()> {
    let name = tag_of(n);
    let names: Vec<String> = n.attrs.iter().map(|a| a.name.to_string()).collect();
    if names.is_empty() {
        return Ok(());
    }
    let has = |attr: &str| names.iter().any(|a| a == attr);
    let table_style = document && one_of(&name, &["table", "tr", "td", "th"]);
    // These containers have no formatting lowering: authored presentation
    // is rejected rather than dropped.
    if one_of(
        &name,
        &["table", "tr", "td", "th", "tbody", "thead", "tfoot"],
    ) {
        for a in &names {
            if one_of(a, TABLE_FORMATTING_ATTRS)
                && (a != "style" || !table_style)
                && !(document && is_cell_padding(&name, a))
            {
                return Err(table_attr_err(&name, a, document));
            }
        }
    }
    if has("style") && !is_paragraph_tag(&name) && !table_style && !takes_run_style(n) {
        return Err(fault(
            "@style",
            format!(
                "unsupported HTML style attribute on <{name}>; apply formatting to paragraphs or inline spans"
            ),
        ));
    }
    if has(INDENT_CHARS_ATTR) && !is_paragraph_tag(&name) {
        return Err(indent_chars_err(format!(
            "is an attribute of a paragraph element (<p>, <h1>..<h6>), not of <{name}>"
        )));
    }
    match names.iter().find(|a| !takes_attribute(&name, a)) {
        Some(a) => Err(unknown_attribute(&name, a)),
        None => Ok(()),
    }
}

/// unknown_attribute refuses attribute attr of element name, which the
/// dialect does not have there.
pub(crate) fn unknown_attribute(name: &str, attr: &str) -> gostd::Error {
    let what = format!("unknown HTML attribute {attr} on <{name}>");
    let instead = match attr {
        "latex" => "; an equation's LaTeX is its text".to_string(),
        _ => match attr.strip_prefix("data-docx-") {
            Some(rest) => format!("; attributes have no docx prefix, write data-{rest}"),
            None => String::new(),
        },
    };
    fault(format!("@{attr}"), what + &instead)
}

/// takesRunStyle reports whether n is a formatting element whose style is
/// text formatting.
pub(crate) fn takes_run_style(n: &htmlx::Node) -> bool {
    one_of(
        &n.tag,
        &[
            "span", "strong", "b", "em", "i", "u", "s", "strike", "sup", "sub",
        ],
    ) && ![
        "data-field",
        "data-comment-start",
        "data-comment-end",
        "data-format-change",
    ]
    .iter()
    .any(|a| has_attr(n, a))
}

/// isParagraphTag reports whether name is p or a heading tag.
pub(crate) fn is_paragraph_tag(name: &str) -> bool {
    matches!(name, "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// unknown_element refuses element name, which the dialect does not have.
pub(crate) fn unknown_element(name: &str) -> gostd::Error {
    fault(
        format!("<{name}>"),
        format!("unsupported HTML element <{name}>"),
    )
}

/// hasChildNamed reports whether n has an element child named in names.
pub(crate) fn has_child_named(n: &htmlx::Node, names: &[&str]) -> bool {
    n.kids.iter().any(|c| names.contains(&c.tag.as_ref()))
}

/// wrap surrounds body with an open and close event.
pub(crate) fn wrap(name: &str, a: Vec<TagAttr>, body: Vec<Ev>) -> Vec<Ev> {
    let mut out = Vec::with_capacity(body.len() + 2);
    out.push(open_ev(name, a));
    out.extend(body);
    out.push(close_ev(name));
    out
}

impl Lower<'_> {
    /// children lowers every child of n into events.
    pub(crate) fn children(&mut self, n: &htmlx::Node, inline: bool) -> gostd::Result<Vec<Ev>> {
        let mut out = Vec::new();
        for c in kids(n) {
            out.extend(self.node(&c, inline)?);
        }
        Ok(out)
    }

    /// node lowers node n into dialect events, dispatching on its element.
    pub(crate) fn node(&mut self, n: &htmlx::Node, inline: bool) -> gostd::Result<Vec<Ev>> {
        let tag = tag_of(n);
        let name = tag.as_str();
        if name.is_empty() {
            let t = n.text.clone();
            return Ok(vec![text_ev(if inline {
                t.replace(['\n', '\r'], " ")
            } else {
                t
            })]);
        }
        if known_element(name).is_none() {
            return Err(unknown_element(name));
        }
        check_attrs(n, self.document)?;
        if self.document && name == "span" && is_page_field(n) {
            // read shows a page field as a placeholder (data-ref); a new
            // document has nothing to keep, so it is a new field, as
            // <page-number/> and <page-count/> are.
            return self.span(n, inline);
        }
        if (self.document || self.plan_notes && !has_attr(n, "data-ref"))
            && name == "sup"
            && has_attr(n, "data-note")
        {
            return note_ref(n, inline);
        }
        if self.document && name == "aside" {
            return self.notes(n, inline);
        }
        if self.in_notes
            && name == "opaque"
            && !has_attr(n, "data-ref")
            && n.attr("data-kind") == Some("note-mark")
        {
            return new_note_mark(inline);
        }
        let new_image = self.document && (name == "img" || name == "image");
        if name == "opaque"
            || !new_image && n.attr("data-ref").is_some_and(|r| r.contains("opaque:"))
        {
            return placeholder(n, inline);
        }
        match name {
            "html" | "body" | "main" | "article" => self.children(n, inline),
            "head" => lower_head(n).map(|()| Vec::new()),
            "div" | "blockquote" => {
                if inline {
                    gostd::bail!("<{name}> is block content; use a paragraph operation");
                }
                if has_child_named(
                    n,
                    &[
                        "p",
                        "h1",
                        "h2",
                        "h3",
                        "h4",
                        "h5",
                        "h6",
                        "div",
                        "table",
                        "ul",
                        "ol",
                        "blockquote",
                    ],
                ) {
                    return self.children(n, false);
                }
                let body = self.children(n, true)?;
                let a = if name == "blockquote" {
                    vec![valued("class", "Quote")]
                } else {
                    Vec::new()
                };
                Ok(wrap("p", a, body))
            }
            "section" => {
                if inline || !self.document {
                    gostd::bail!("sections require document HTML");
                }
                let first = has_attr(n, "first-page") || n.attr("data-first-page") == Some("true");
                let mut out = vec![empty_ev(
                    "section",
                    if first {
                        vec![bare("first-page")]
                    } else {
                        Vec::new()
                    },
                )];
                out.extend(self.children(n, false)?);
                Ok(out)
            }
            "header" | "footer" => self.chrome(n, inline),
            _ if is_paragraph_tag(name) => self.paragraph(n, inline),
            "ol" | "ul" => self.list(n, inline),
            "li" => self.list_item(n, inline),
            "table" | "tr" | "td" | "th" => {
                if inline {
                    gostd::bail!("tables are not inline content");
                }
                let mut a = attrs(n, &[("colspan", "colspan"), ("rowspan", "rowspan")]);
                let style = format!(
                    "{}{}",
                    cell_padding_css(n)?,
                    n.attr("style").unwrap_or_default()
                );
                if !style.is_empty() {
                    a.push(valued("style", style));
                }
                let cell = name == "td" || name == "th";
                let body = if cell
                    && !has_child_named(
                        n,
                        &["p", "h1", "h2", "h3", "h4", "h5", "h6", "table", "ul", "ol"],
                    ) {
                    wrap("p", Vec::new(), self.children(n, true)?)
                } else {
                    self.children(n, false)?
                };
                Ok(wrap(if cell { "td" } else { name }, a, body))
            }
            "tbody" | "thead" | "tfoot" => self.children(n, false),
            "strong" | "b" | "em" | "i" | "u" | "s" | "strike" | "sup" | "sub" | "ins" | "del" => {
                self.formatting(n, inline)
            }
            "mark" => {
                if !inline {
                    gostd::bail!("<mark> requires a paragraph");
                }
                let value = n.attr("data-highlight").unwrap_or("yellow");
                parse_highlight_color(value)?;
                let body = self.children(n, true)?;
                Ok(wrap("mark", vec![valued("data-highlight", value)], body))
            }
            "span" => self.span(n, inline),
            "a" => {
                let Some(mut href) = n.attr("href") else {
                    gostd::bail!("<a> requires href");
                };
                if !safe_url(href) {
                    return Err(fault("@href", "unsupported hyperlink URL scheme"));
                }
                if href == "#"
                    && let Some(kept) = n.attr("data-href")
                    && !kept.is_empty()
                    && !safe_url(kept)
                {
                    // read's form of a link to another scheme (file:, ...): the
                    // build keeps it only where it is a link the replaced
                    // paragraph already has (Options.OwnLink), else it is "#".
                    href = kept;
                }
                let body = self.children(n, true)?;
                Ok(wrap("a", vec![valued("href", href)], body))
            }
            "br" => Ok(vec![empty_ev("br", attrs(n, &[("data-break", "type")]))]),
            "img" | "image" => {
                if !inline {
                    gostd::bail!("images require a paragraph");
                }
                if self.document {
                    let src = n.attr("src").unwrap_or_default();
                    if !src.starts_with("data:") {
                        // A new document has no images to point at: read's <img>
                        // (its data-ref and data-image-* derived) is a new image
                        // once its src is the image's data: URL.
                        return Err(gostd::Error::of(ImageSourceError {
                            src: src.to_string(),
                        }));
                    }
                }
                let a = attrs(
                    n,
                    &[
                        ("src", "src"),
                        ("width", "w"),
                        ("height", "h"),
                        ("alt", "alt"),
                    ],
                );
                Ok(vec![empty_ev("image", a)])
            }
            "equation" => self.equation(n),
            "page-number" | "page-count" => {
                if !blank(&self.children(n, true)?) {
                    gostd::bail!("page-number/page-count helpers must be empty");
                }
                let instr = if name == "page-number" {
                    "PAGE"
                } else {
                    "NUMPAGES"
                };
                Ok(wrap(
                    "field",
                    vec![valued("instr", instr)],
                    vec![text_ev("1")],
                ))
            }
            "footnote" | "endnote" => {
                let body = self.children(n, true)?;
                Ok(wrap(name, Vec::new(), body))
            }
            _ => Err(unknown_element(name)),
        }
    }
}

/// ImageSourceError is an image of document HTML whose src is not a
/// data: URL: read's asset address (assets/iN.png), a URL, or none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImageSourceError {
    pub src: String,
}

impl ErrorValue for ImageSourceError {
    fn message(&self) -> String {
        if self.src.starts_with("assets/") {
            return format!(
                "<img src=\"{}\"> is read's address of an image of the document it read; \
                 a new document builds an image from its bytes: put the asset's data_url from `{}` in src",
                self.src,
                cli::spell("docx", "read <file> --kind assets")
            );
        }
        "an image's src is a data: URL (data:<mime>;base64,<bytes>); create fetches nothing"
            .to_string()
    }
}

/// isPageField reports a span read writes for a PAGE or NUMPAGES field.
pub(crate) fn is_page_field(n: &htmlx::Node) -> bool {
    n.attr("data-field")
        .is_some_and(|f| f == "PAGE" || f == "NUMPAGES")
}

/// lowerHead validates the document head children, allowing only meta, title and stylesheets.
pub(crate) fn lower_head(n: &htmlx::Node) -> gostd::Result<()> {
    for c in kids(n) {
        let tag = tag_of(&c);
        if tag.is_empty() {
            continue;
        }
        if !one_of(&tag, &["meta", "title", "style"]) {
            gostd::bail!("unsupported document head element <{tag}>");
        }
        if tag == "style" && trim_space(&c.text_content()) != trim_space(CSS) {
            gostd::bail!("authored stylesheets are unsupported; use inline document formatting");
        }
    }
    Ok(())
}

/// listAttrs returns the tag attributes describing list li.
pub(crate) fn list_attrs(li: &List) -> Vec<TagAttr> {
    let mut a = vec![
        valued("list-id", li.id.to_string()),
        valued("list-parent", li.parent.to_string()),
        valued("list-level", li.level.to_string()),
        valued("list-format", li.format.as_str()),
        valued("list-start", li.start.to_string()),
    ];
    if li.start_set {
        a.push(valued("list-start-set", "true"));
    }
    if li.key.ok {
        a.push(valued("list-key", li.key.v.as_str()));
    }
    if li.level_text.ok {
        a.push(valued("list-level-text", li.level_text.v.as_str()));
    }
    a
}

pub(crate) static RUN_CSS_PROPERTIES: &[&str] = &[
    "color",
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "text-decoration",
    "text-decoration-line",
    "vertical-align",
];

/// blank reports whether events serialize to only whitespace: a tag never
/// does.
pub(crate) fn blank(evs: &[Ev]) -> bool {
    evs.iter()
        .all(|e| e.kind == EvKind::Text && e.text.chars().all(unicode::is_space))
}

/// addDecoration is the lowered span's private attribute for <u> and <s>:
/// its value is a text-decoration declaration whose line is added to the
/// enclosing decoration. The span lowering never copies it from input.
pub(crate) const ADD_DECORATION: &str = "add-decoration";

impl Lower<'_> {
    /// chrome lowers a header or footer element, resolving its kind and body.
    pub(crate) fn chrome(&mut self, n: &htmlx::Node, inline: bool) -> gostd::Result<Vec<Ev>> {
        if inline || !self.document {
            gostd::bail!("headers/footers require document HTML");
        }
        let kind = n.attr("data-kind").unwrap_or_else(|| {
            let kind = ["first", "even"].into_iter().find(|kind| has_attr(n, kind));
            kind.unwrap_or("default")
        });
        let a = match kind {
            "default" => Vec::new(),
            "first" | "even" => vec![bare(kind)],
            _ => gostd::bail!("unknown header/footer kind"),
        };
        let body = self.children(n, false)?;
        Ok(wrap(&tag_of(n), a, body))
    }

    /// paragraph lowers a paragraph element, appending list attributes and a trailing newline.
    pub(crate) fn paragraph(&mut self, n: &htmlx::Node, inline: bool) -> gostd::Result<Vec<Ev>> {
        if inline {
            gostd::bail!("paragraph elements are not allowed in inline content");
        }
        let mut a = attrs(
            n,
            &[
                ("id", "id"),
                ("data-style", "data-style"),
                ("class", "class"),
                ("style", "style"),
                ("data-break-ins", "break-ins"),
                ("data-break-del", "break-del"),
                (INDENT_CHARS_ATTR, INDENT_CHARS_ATTR),
            ],
        );
        if let Some(li) = self.lists.last() {
            a.extend(list_attrs(li));
        }
        let mut body = self.children(n, true)?;
        let css = n.attr("style");
        if let Some(css) = &css {
            paragraph_properties(css).map_err(style_fault)?;
        }
        if let Some(chars) = n.attr(INDENT_CHARS_ATTR) {
            check_indent_chars(chars, css.unwrap_or(""))?;
        }
        if let Some(css) = &css {
            let decls = declarations(css)?;
            check_empty_run_css(&decls, &body)?;
            let run = paragraph_run_css(&decls);
            if !run.is_empty() {
                body = wrap("span", vec![valued("style", run)], body);
            }
        }
        let mut out = wrap(&tag_of(n), a, body);
        out.push(text_ev("\n"));
        Ok(out)
    }

    /// list lowers an ordered or unordered list, assigning it a fresh list id.
    pub(crate) fn list(&mut self, n: &htmlx::Node, inline: bool) -> gostd::Result<Vec<Ev>> {
        if inline {
            gostd::bail!("lists are not inline content");
        }
        self.next_list += 1;
        let start = match n.attr("start") {
            None => 1,
            Some(text) => match parse_u32(text) {
                None => gostd::bail!("list start must be a positive integer"),
                Some(0) => gostd::bail!("list start must be positive"),
                Some(start) => start,
            },
        };
        let format = if tag_of(n) == "ol" {
            match n.attr("type").unwrap_or("1") {
                "1" => "decimal",
                "a" => "lowerLetter",
                "A" => "upperLetter",
                "i" => "lowerRoman",
                "I" => "upperRoman",
                _ => gostd::bail!("unsupported ordered list type"),
            }
        } else {
            "bullet"
        };
        let li = self.list_attributes(
            n,
            List {
                id: self.next_list,
                format: format.to_string(),
                start,
                ..List::default()
            },
        )?;
        self.lists.push(li);
        let out = self.children(n, false);
        self.lists.pop();
        out
    }

    /// listItem lowers an li, wrapping loose text and nested lists into paragraphs.
    pub(crate) fn list_item(&mut self, n: &htmlx::Node, inline: bool) -> gostd::Result<Vec<Ev>> {
        let li = match self.lists.last() {
            Some(li) if !inline => li,
            _ => gostd::bail!("<li> requires an enclosing list"),
        };
        // listParagraph wraps text as a paragraph carrying the list's
        // attributes, without the white space at its edges: the line breaks
        // and indents of the HTML around the text.
        let id = li.id.to_string();
        let list = list_attrs(li);
        let list_paragraph = |mut text: Vec<Ev>| {
            let edge = |c: char| c.is_ascii_whitespace();
            let text = trim_events(trim_events(&mut text, &edge, false), &edge, true);
            wrap("p", list.clone(), text.to_vec())
        };
        let mut out = Vec::new();
        let mut pending = Vec::new();
        for c in kids(n) {
            if one_of(
                &tag_of(&c),
                &["p", "h1", "h2", "h3", "h4", "h5", "h6", "ol", "ul"],
            ) {
                let text = std::mem::take(&mut pending);
                if !blank(&text) {
                    out.extend(list_paragraph(text));
                }
                out.extend(self.node(&c, false)?);
                continue;
            }
            pending.extend(self.node(&c, true)?);
        }
        if !blank(&pending) || out.is_empty() {
            out.extend(list_paragraph(pending));
        }
        // Each additional paragraph of this list explicitly belongs to this
        // item; nested lists have ids of their own and are left untouched.
        let mut seen = false;
        for e in out.iter_mut().filter(|e| e.kind == EvKind::Open) {
            if let Some(j) = e
                .attrs
                .iter()
                .position(|a| a.name == "list-id" && a.value.v == id)
            {
                if seen {
                    e.attrs.insert(j + 1, valued("list-continuation", "true"));
                }
                seen = true;
            }
        }
        Ok(out)
    }

    /// formatting lowers inline formatting elements into their dialect tags.
    pub(crate) fn formatting(&mut self, n: &htmlx::Node, inline: bool) -> gostd::Result<Vec<Ev>> {
        let name = tag_of(n);
        if !inline {
            gostd::bail!("<{name}> requires a paragraph");
        }
        let tag = match name.as_str() {
            "strong" => "b",
            "em" => "i",
            "strike" => "s",
            name => name,
        };
        if tag != "ins" && tag != "del" && !has_attr(n, "data-format-change") {
            let base = match tag {
                "b" => "font-weight:bold",
                "i" => "font-style:italic",
                "u" => "text-decoration:underline",
                "s" => "text-decoration:line-through",
                "sup" => "vertical-align:super",
                _ => "vertical-align:sub",
            };
            let style = n.attr("style").unwrap_or_default(); // absent style is ""
            // Nested native formatting is legal HTML; a stack of spans keeps
            // the inherited format instead of toggling it off.
            let body = self.children(n, true)?;
            if tag == "u" || tag == "s" {
                // <u> and <s> add their line to the decoration around them
                // (<u><s> is underlined and struck, as read shows such a
                // run), where a span's text-decoration sets both outright.
                return Ok(wrap(
                    "span",
                    vec![valued(ADD_DECORATION, base), valued("style", style)],
                    body,
                ));
            }
            return Ok(wrap(
                "span",
                vec![valued("style", format!("{base};{style}"))],
                body,
            ));
        }
        let a = attrs(
            n,
            &[
                ("data-revision", "id"),
                ("data-author", "author"),
                ("data-format-change", "pending"),
                ("id", "id"),
            ],
        );
        let body = self.children(n, true)?;
        Ok(wrap(tag, a, body))
    }

    /// span lowers a span into comment, field or styled inline events.
    pub(crate) fn span(&mut self, n: &htmlx::Node, inline: bool) -> gostd::Result<Vec<Ev>> {
        if !inline {
            gostd::bail!("<span> requires a paragraph");
        }
        if let Some(id) = n.attr("data-comment-start") {
            return Ok(vec![empty_ev("comment-start", vec![valued("id", id)])]);
        }
        if let Some(id) = n.attr("data-comment-end") {
            return Ok(vec![empty_ev("comment-end", vec![valued("id", id)])]);
        }
        if let Some(instr) = n.attr("data-field") {
            let body = self.children(n, true)?;
            return Ok(wrap("field", vec![valued("instr", instr)], body));
        }
        let a = attrs(
            n,
            &[
                ("style", "style"),
                ("data-style", "data-style"),
                ("data-format-change", "pending"),
                ("data-revision", "id"),
                ("data-author", "author"),
            ],
        );
        let body = self.children(n, true)?;
        Ok(wrap("span", a, body))
    }

    /// equation lowers <equation display="inline|block">LaTeX</equation>, the
    /// one equation form docx accepts. Its content is HTML text, so character
    /// references are decoded (write a less-than sign as &lt; or \lt) and a raw
    /// < starts a tag, which is an error. The LaTeX is converted here, so a bad
    /// equation fails the input as a whole.
    pub(crate) fn equation(&self, n: &htmlx::Node) -> gostd::Result<Vec<Ev>> {
        let Some(display) = n
            .attr("display")
            .filter(|d| matches!(*d, "inline" | "block"))
        else {
            gostd::bail!("<equation> requires display=\"inline\" or display=\"block\"");
        };
        let mut latex = String::new();
        for c in kids(n) {
            let tag = tag_of(&c);
            if !tag.is_empty() {
                gostd::bail!("<equation> holds LaTeX text only; found <{tag}> (write < as &lt;)");
            }
            latex.push_str(c.text.as_str());
        }
        if trim_space(&latex).is_empty() {
            gostd::bail!("<equation> is empty");
        }
        let eq = self.eq.ok_or_else(err_no_equations)?;
        let omml = eq(&latex, display == "block")
            .map_err(|err| gostd::errorf!("invalid LaTeX equation: {err}"))?;
        let mut open = open_ev("equation", vec![valued("display", display)]);
        open.omml = omml;
        open.ref_ = n.attr("data-ref").unwrap_or_default().to_string();
        Ok(vec![open, text_ev(latex), close_ev("equation")])
    }
}

/// opaqueRef splits a placeholder's address, opaque:N after a paragraph
/// address and a slash where the paragraph has one, into the paragraph
/// part (with its slash) and opaque:N; None for any other text. It matches
/// ^([0-9A-Fa-f]{8}(~[1-9][0-9]*)?/)?opaque:[1-9][0-9]{0,8}$.
pub(crate) fn opaque_ref(s: &str) -> Option<(&str, &str)> {
    let number =
        |s: &str| !s.starts_with('0') && !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    let at = s.find('/').map_or(0, |slash| slash + 1);
    let (para, opaque) = s.split_at(at);
    if !opaque
        .strip_prefix("opaque:")
        .is_some_and(|n| n.len() <= 9 && number(n))
    {
        return None;
    }
    if let Some(para) = para.strip_suffix('/') {
        let (id, copy) = match para.split_once('~') {
            Some((id, copy)) => (id, Some(copy)),
            None => (para, None),
        };
        if id.len() != 8
            || !id.bytes().all(|c| c.is_ascii_hexdigit())
            || copy.is_some_and(|c| !number(c))
        {
            return None;
        }
    }
    Some((para, opaque))
}

/// placeholder lowers an element that carries a placeholder's address
/// (docs/contract.md, section 7): <opaque data-ref data-kind>, or the
/// rendering read gives the content (an <img>, a note reference's <sup>,
/// a field's or content control's <span>) with its data-ref. It stands
/// for that existing content, wherever the HTML puts it; its other
/// attributes are derived, and its text must be the content's as read
/// shows it (it is not editable here). An <img>'s src goes to the atom,
/// for the operation to resolve in the document (ruling B41); it is never
/// opened as a file.
pub(crate) fn placeholder(n: &htmlx::Node, inline: bool) -> gostd::Result<Vec<Ev>> {
    let Some(address) = n.attr("data-ref") else {
        gostd::bail!(
            "<opaque> stands for existing content and needs the data-ref read gave it; new content cannot be written as a placeholder"
        );
    };
    let Some((para, opaque)) = opaque_ref(address) else {
        gostd::bail!(
            "malformed placeholder address data-ref=\"{address}\" (expected 0A1B2C3D/opaque:N)"
        );
    };
    if !inline {
        gostd::bail!("a placeholder (data-ref=\"{address}\") requires a paragraph");
    }
    let tag = tag_of(n);
    let mut kind = n.attr("data-kind").unwrap_or_default();
    if kind.is_empty()
        && tag == "sup"
        && let Some(note) = n.attr("data-note")
    {
        // read shows a note reference as <sup data-note data-ref>: its
        // kind is the placeholder's (footnote, endnote).
        kind = note;
    }
    let mut e = empty_ev(
        "opaque",
        vec![valued("data-ref", address), valued("data-kind", kind)],
    );
    e.ref_ = para.to_ascii_uppercase() + opaque;
    e.content = n.text_content();
    if tag == "img" || tag == "image" {
        e.src = n.attr("src").unwrap_or_default().to_string();
        e.img = true;
    }
    Ok(vec![e])
}

/// SafeURL reports whether a hyperlink href may be written as a new
/// link, white space around it set aside: an internal link (#name, or
/// "" for none) with no control character, or a target linkurl.Allowed
/// takes (http, https, mailto or tel). Every other scheme and a target
/// with no scheme (a relative, drive or UNC path) are refused (rulings
/// F3, owner decision 2026-12-15); read shows such a stored link as
/// href="#" with the target in data-href, which the build keeps where
/// the paragraph already has it (rulings R4).
pub fn safe_url(value: &str) -> bool {
    let value = trim_space(value);
    if value.is_empty() || value.starts_with('#') {
        return !value.chars().any(unicode::is_control);
    }
    linkurl::allowed(value)
}

/// serialize writes events as dialect markup, escaped as docxdriver's
/// lowering writes it. Note bodies (Atom.Inner) keep this form.
pub(crate) fn serialize(evs: &[Ev]) -> String {
    let mut b = String::new();
    for e in evs {
        match e.kind {
            EvKind::Text => b.push_str(&escape_text(&e.text)),
            EvKind::Close => {
                b.push_str("</");
                b.push_str(&e.name);
                b.push('>');
            }
            EvKind::Open => {
                b.push('<');
                b.push_str(&e.name);
                for a in &e.attrs {
                    b.push(' ');
                    b.push_str(&a.name);
                    if a.value.ok {
                        b.push_str("=\"");
                        b.push_str(&escape_attr(&a.value.v));
                        b.push('"');
                    }
                }
                b.push_str(if e.self_closing { "/>" } else { ">" });
            }
        }
    }
    b
}

/// paragraphRunCSS keeps the run declarations from paragraph CSS.
pub(crate) fn paragraph_run_css(decls: &[Decl]) -> String {
    let run = decls.iter().filter(|d| one_of(&d.name, RUN_CSS_PROPERTIES));
    run.map(|d| format!("{}:{};", d.name, d.value)).collect()
}

/// StyleFormat validates a named style and returns its run formatting.
/// A character style may only supply inline properties.
pub fn style_format(css: &str, character: bool) -> gostd::Result<Fmt> {
    let decls = declarations(css)?;
    if decls.is_empty() {
        gostd::bail!("a style needs at least one declaration");
    }
    if decls.iter().any(|d| d.name == "white-space") {
        gostd::bail!("unsupported style property white-space");
    }
    if character {
        return apply_inline_css(Fmt::default(), css);
    }
    paragraph_properties(css)?;
    apply_inline_css(Fmt::default(), &paragraph_run_css(&decls))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_urls() {
        for (input, want) in [
            ("https://x", true),
            (" HTTP://x", true),
            ("mailto:a@b", true),
            ("tel:1", true),
            ("#frag", true),
            ("", true),
            ("#a\u{1}", false),
            ("rel/path", false),
            ("javascript:x", false),
            ("data:x", false),
            ("http://x\u{1}", false),
        ] {
            assert_eq!(safe_url(input), want, "{input}");
        }
    }

    #[test]
    fn opaque_refs() {
        assert_eq!(opaque_ref("opaque:1"), Some(("", "opaque:1")));
        assert_eq!(
            opaque_ref("0a1b2c3d~12/opaque:123456789"),
            Some(("0a1b2c3d~12/", "opaque:123456789"))
        );
        for bad in [
            "",
            "/opaque:1",
            "opaque:0",
            "opaque:01",
            "opaque:1234567890",
            "opaque:1\n",
            "x/opaque:1",
            "0a1b2c3d/a/opaque:1",
            "0a1b2c3d~/opaque:1",
            "0a1b2c3d~01/opaque:1",
            "0a1b2c3é/opaque:1",
        ] {
            assert_eq!(opaque_ref(bad), None, "{bad}");
        }
    }

    #[test]
    fn whole_documents() {
        assert!(document("\n <!DocType html>") && document("<HTML>"));
        assert!(!document("<p>") && !document("<htm") && !document("<!doctypé"));
    }

    #[test]
    fn serialized_events() {
        let evs = [
            open_ev("a", vec![valued("href", "\"&"), bare("x")]),
            text_ev("<\"é"),
            empty_ev("br", Vec::new()),
            close_ev("a"),
        ];
        assert_eq!(
            serialize(&evs),
            "<a href=\"&quot;&amp;\" x>&lt;\"é<br/></a>"
        );
        assert!(!blank(&evs) && blank(&[text_ev(" \n")]) && blank(&[]));
    }

    #[test]
    fn placeholder_input() {
        let items = parse_fragment(
            concat!(
                r#"<p>a<opaque data-ref="0000000a/opaque:1" data-kind="drawing"></opaque>"#,
                r#"<span data-field="REF x" data-ref="0000000A/opaque:2">r<b>es</b></span>"#,
                r#"<img src="assets/i1.png" data-ref="opaque:3"></p>"#
            ),
            None,
        )
        .expect("parses");
        let got: Vec<String> = items
            .iter()
            .filter(|it| it.atom.kind == AtomKind::AtomOpaque)
            .map(|it| {
                format!(
                    "{}={}",
                    it.atom.atom_object.as_ref().map_or("", |o| &o.ref_),
                    it.atom.text
                )
            })
            .collect();
        assert_eq!(
            got,
            ["0000000A/opaque:1=", "0000000A/opaque:2=res", "opaque:3="]
        );
        for bad in [
            r#"<p><opaque data-kind="drawing"></opaque></p>"#,
            r#"<p><opaque data-ref="0000000A/opaque:0"></opaque></p>"#,
            r#"<p><span data-ref="x/opaque:1">a</span></p>"#,
            r#"<opaque data-ref="opaque:1"></opaque>"#,
        ] {
            assert!(parse_fragment(bad, None).is_err(), "{bad}");
        }
    }
}
