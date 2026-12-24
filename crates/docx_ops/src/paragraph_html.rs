use crate::*;
use std::rc::Rc;

/// paragraphHTML is one html value of an operation that writes a whole
/// paragraph (paragraph.insert; paragraph.replace when it is ported):
/// either one block element, <p> or <h1>..<h6> as read shows it, whose
/// storable attributes set the paragraph's properties, or bare inline
/// content, which is the content alone.
#[derive(Clone, Default)]
pub(crate) struct ParagraphHTML {
    pub atoms: Vec<docx_html::Atom>,
    /// Notes are the notes of the value's trailing <aside data-notes>,
    /// read's form of the notes its references name (paragraph.insert and
    /// paragraph.replace only; plan_notes.go).
    pub notes: Vec<docx_html::Note>,
    /// Attrs are the block element's storable attributes (its tag, its
    /// style and its paragraph CSS); nil for bare inline content.
    pub attrs: Option<Rc<docx_html::ParaAttrs>>,
}

/// The refusals of a paragraph's html, each at the html field.
pub(crate) const ERR_SEVERAL_PARAGRAPHS: &str =
    "one paragraph per html value; use the list form for several";

pub(crate) const ERR_MIXED_PARAGRAPH: &str = "html is one paragraph element (<p> or <h1>..<h6>) or inline content, not inline content with a paragraph element in it; one paragraph per html value; use the list form for several";

/// The refusal of a table in a paragraph's html.
const ERR_TABLE_IN_PARAGRAPH: &str =
    "html is one paragraph and holds no table: table.insert adds a table, its text in cells";

/// has_table reports whether html s has a table element.
fn has_table(s: &str) -> bool {
    s.to_ascii_lowercase().contains("<table")
}

/// page_element is the refusal of html s that has a header, a footer or a
/// section, which are no part of a paragraph.
fn page_element(s: &str) -> Option<gostd::Error> {
    let s = s.to_ascii_lowercase();
    let (name, op) = [
        ("header", "header.set writes a section's header"),
        ("footer", "footer.set writes a section's footer"),
        ("section", "section.set_boundary starts a section"),
    ]
    .into_iter()
    .find(|(name, _)| {
        let after = s.split_once(&format!("<{name}")).map(|(_, after)| after);
        after.is_some_and(|a| a.starts_with(|c: char| c.is_ascii_whitespace() || "/>".contains(c)))
    })?;
    Some(gostd::errors::new(format!(
        "html is one paragraph and holds no <{name}>: {op}"
    )))
}

/// blockStart reports whether s opens with a paragraph element: Go's
/// `(?i)^\s*<(p|h[1-6])[\s/>]`.
pub(crate) fn block_start(s: &str) -> bool {
    let space = |c: &u8| matches!(c, b'\t' | b'\n' | b'\x0c' | b'\r' | b' ');
    let b = s.as_bytes();
    let start = b.iter().position(|c| !space(c)).unwrap_or(b.len());
    let after = match &b[start..] {
        [b'<', b'p' | b'P', rest @ ..] | [b'<', b'h' | b'H', b'1'..=b'6', rest @ ..] => {
            rest.first()
        }
        _ => None,
    };
    after.is_some_and(|c| space(c) || matches!(c, b'/' | b'>'))
}

/// parseParagraphHTML reads one html value of a paragraph. The derived
/// attributes read writes on a paragraph (its id, revision marks on the
/// paragraph mark, list membership and marker, which other operations
/// own) are ignored, so a paragraph's markup as read shows it can be
/// sent back as it is.
pub(crate) fn parse_paragraph_html(s: &str) -> std::result::Result<ParagraphHTML, gostd::Error> {
    parse_paragraph(s, &mut docx_build::inline_atoms, &docx_html::parse_fragment)
}

/// parseInsertHTML is parseParagraphHTML for paragraph.insert, whose
/// html may carry new notes in read's form (parseNotesForm).
pub(crate) fn parse_insert_html(s: &str) -> std::result::Result<ParagraphHTML, gostd::Error> {
    parse_notes_form(s, &mut docx_build::inline_atoms)
}

/// parseReplacementHTML reads the html of paragraph.replace: a whole
/// paragraph's content as read shows it, so linked and unlinked text and
/// several links may mix (docxdriver's one-link rule is for inserted
/// text), and placeholders and equations carry their addresses. An
/// equation sent back is in the link the html has around it, as a
/// placeholder is.
pub(crate) fn parse_replacement_html(s: &str) -> std::result::Result<ParagraphHTML, gostd::Error> {
    let mut c = parse_notes_form(s, &mut docx_build::paragraph_atoms)?;
    for a in &mut c.atoms {
        if a.kind == docx_html::AtomKind::AtomEquation
            && let Some(object) = &a.atom_object
        {
            a.link = object.in_link.clone();
        }
    }
    Ok(c)
}

/// InlineFn turns a fragment's items into a paragraph's atoms.
pub(crate) type InlineFn<'a> =
    dyn FnMut(&[docx_html::Item]) -> std::result::Result<Vec<docx_html::Atom>, gostd::Error> + 'a;

/// FragmentFn parses an html fragment into its items.
pub(crate) type FragmentFn<'a> = dyn Fn(&str, docx_html::LatexToOMML) -> std::result::Result<Vec<docx_html::Item>, gostd::Error>
    + 'a;

/// parseParagraph parses html s into a paragraph's atoms and attributes,
/// its content lowered by fragment.
pub(crate) fn parse_paragraph(
    s: &str,
    inline: &mut InlineFn<'_>,
    fragment: &FragmentFn<'_>,
) -> std::result::Result<ParagraphHTML, gostd::Error> {
    let parse = |s: &str| {
        fragment(s, Some(&docx_math::la_te_x_to_omml)).map_err(|err| {
            if has_table(s) {
                gostd::errors::new(ERR_TABLE_IN_PARAGRAPH)
            } else if let Some(refusal) = page_element(s) {
                refusal
            } else if is_stray_paragraph_end(&err) {
                gostd::errors::new(ERR_MIXED_PARAGRAPH)
            } else {
                err
            }
        })
    };
    if !block_start(s) {
        // A syntax error's place is the one in s.
        let items = parse(&format!("<p>{s}</p>"))
            .map_err(|err| docx_html::syntax_error(s).map_or(err, |(syntax, _)| syntax))?;
        return Ok(ParagraphHTML {
            atoms: inline(&items)?,
            ..Default::default()
        });
    }
    let items = parse(s)?;
    let mut attrs: Option<docx_html::ParaAttrs> = None;
    for para in items
        .iter()
        .filter(|it| it.kind == docx_html::ItemKind::ItemParaOpen)
        .filter_map(|it| it.para.as_deref())
    {
        if attrs.is_some() {
            return Err(gostd::errors::new(ERR_SEVERAL_PARAGRAPHS));
        }
        attrs = Some(docx_html::ParaAttrs {
            break_ins: Default::default(),
            break_del: Default::default(),
            num: Default::default(),
            list: Default::default(),
            ..para.clone()
        });
    }
    let Some(mut attrs) = attrs else {
        return Err(gostd::errors::new(if has_table(s) {
            ERR_TABLE_IN_PARAGRAPH
        } else {
            ERR_MIXED_PARAGRAPH
        }));
    };
    if attrs.tag != "p" && attrs.class.ok {
        // read shows a heading's style as data-style; it is the tag's.
        if attrs.class.v
            != docx_build::style_of(&docx_html::ParaAttrs {
                tag: attrs.tag.clone(),
                ..Default::default()
            })
        {
            return Err(gostd::errorf!(
                "<{}> takes its style from the tag; {} is only for <p>",
                attrs.tag,
                attrs.style_attr()
            ));
        }
        attrs.class = Default::default();
    }
    Ok(ParagraphHTML {
        atoms: inline(&items)?,
        attrs: Some(Rc::new(attrs)),
        ..Default::default()
    })
}

/// isStrayParagraphEnd reports whether err is the HTML front end's
/// refusal of a paragraph's end tag with nothing to close, which is what
/// a paragraph element inside inline content (or after it) reads as.
pub(crate) fn is_stray_paragraph_end(err: &gostd::Error) -> bool {
    let m = err.to_string();
    ["p", "h1", "h2", "h3", "h4", "h5", "h6"]
        .iter()
        .any(|t| m.contains(&format!("</{t}> has no open <{t}>")))
}
