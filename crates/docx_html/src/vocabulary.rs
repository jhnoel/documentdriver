//! The dialect's vocabulary: every element, attribute and style property
//! docx HTML input takes. The lowering refuses what is not in these
//! tables and `docx help html` prints them, so the page and the parser
//! cannot differ.

use crate::*;

/// Place is where the input takes an element.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// A paragraph itself, in every html value.
    Paragraph,
    /// In a paragraph, in every html value that is not plain text.
    Text,
    /// Around or in the paragraphs of create, header.set and footer.set.
    Blocks,
    /// In create only.
    Document,
    /// Written by read; an operation takes it back only as read shows it.
    Shown,
}

/// Element is one row of the element table.
#[derive(Copy, Clone, Debug)]
pub struct Element {
    /// The names that mean the same.
    pub names: &'static [&'static str],
    pub place: Place,
    pub doc: &'static str,
}

/// element is one row of ELEMENTS.
const fn element(names: &'static [&'static str], place: Place, doc: &'static str) -> Element {
    Element { names, place, doc }
}

/// ELEMENTS are the elements of the dialect.
#[rustfmt::skip]
pub static ELEMENTS: &[Element] = &[
    element(&["p"], Place::Paragraph, "a paragraph"),
    element(&["h1", "h2", "h3", "h4", "h5", "h6"], Place::Paragraph, "a paragraph in the style Heading1 to Heading6"),
    element(&["b", "strong"], Place::Text, "bold"),
    element(&["i", "em"], Place::Text, "italic"),
    element(&["u"], Place::Text, "underlined"),
    element(&["s", "strike"], Place::Text, "struck through"),
    element(&["sup"], Place::Text, "superscript; with data-note a note's reference"),
    element(&["sub"], Place::Text, "subscript"),
    element(&["mark"], Place::Text, "highlighted: data-highlight, or yellow"),
    element(&["span"], Place::Text, "text with a style or data-style"),
    element(&["a"], Place::Text, "a hyperlink to href"),
    element(&["br"], Place::Text, "a line break, or the break data-break names"),
    element(&["equation"], Place::Text, "an equation: its LaTeX, as text"),
    element(&["footnote", "endnote"], Place::Text, "a new note of one paragraph: its reference stands here, its content is the note's text"),
    element(&["ul", "ol"], Place::Blocks, "a list"),
    element(&["li"], Place::Blocks, "a list's item: text, without the white space at its edges, or paragraphs and lists"),
    element(&["blockquote"], Place::Blocks, "paragraphs, or one paragraph in the style Quote"),
    element(&["div"], Place::Blocks, "paragraphs, or one paragraph"),
    element(&["html", "body", "main", "article"], Place::Blocks, "their content; nothing is stored of them"),
    element(&["head"], Place::Blocks, "<meta>, <title> and read's own <style>; nothing is stored of them"),
    element(&["page-number", "page-count"], Place::Blocks, "a new page number or page count field, empty, in a paragraph"),
    element(&["table"], Place::Document, "a table"),
    element(&["thead", "tbody", "tfoot"], Place::Document, "a table's rows; nothing is stored of them"),
    element(&["tr"], Place::Document, "a row"),
    element(&["td", "th"], Place::Document, "a cell: text, or paragraphs, lists and tables; <th> is <td>"),
    element(&["img", "image"], Place::Document, "a new image, in a paragraph"),
    element(&["section"], Place::Document, "starts a section, or holds one as read shows it"),
    element(&["header", "footer"], Place::Document, "the section's header or footer: paragraphs, lists and tables"),
    element(&["ins", "del"], Place::Shown, "a tracked insertion or deletion"),
    element(&["opaque"], Place::Shown, "a placeholder; with data-kind=\"note-mark\" and no data-ref, a new note's mark"),
    element(&["aside"], Place::Shown, "the notes (data-notes) or a text box (data-box)"),
];

/// Attribute is one row of the attribute table.
#[derive(Copy, Clone, Debug)]
pub struct Attribute {
    pub name: &'static str,
    /// The elements it says something on; empty for one read writes to
    /// describe the document, which any element may carry and input
    /// ignores.
    pub on: &'static [&'static str],
    pub doc: &'static str,
}

/// attribute is one row of ATTRIBUTES.
const fn attribute(
    name: &'static str,
    on: &'static [&'static str],
    doc: &'static str,
) -> Attribute {
    Attribute { name, on, doc }
}

/// PARAGRAPHS are the paragraph elements.
const PARAGRAPHS: &[&str] = &["p", "h1", "h2", "h3", "h4", "h5", "h6"];

/// STYLED are the elements a style may stand on.
#[rustfmt::skip]
const STYLED: &[&str] = &[
    "p", "h1", "h2", "h3", "h4", "h5", "h6", "span", "b", "strong", "i", "em", "u", "s", "strike", "sup", "sub",
    "table", "tr", "td", "th",
];

/// ATTRIBUTES are the attributes of the dialect: first those the input
/// reads, then (on is empty) those it ignores.
#[rustfmt::skip]
pub static ATTRIBUTES: &[Attribute] = &[
    attribute("style", STYLED, "CSS, of the properties below; on a table, row or cell in create only"),
    attribute("data-style", &["p", "h1", "h2", "h3", "h4", "h5", "h6", "span"], "the id of a paragraph style, on a <span> of a character style"),
    attribute("class", &["p"], "data-style's other form; without data-style only"),
    attribute(INDENT_CHARS_ATTR, PARAGRAPHS, "indents in characters: left, right, first-line, as in \"left:2;first-line:-1.5\""),
    attribute("href", &["a"], "a http, https, mailto or tel address (after its last # a place in it), or #name, a bookmark"),
    attribute("data-href", &["a"], "beside href=\"#\", the target of a link of another kind the paragraph has: keeps it"),
    attribute("data-highlight", &["mark"], "the highlight colour, by Word's name (yellow, darkBlue)"),
    attribute("data-break", &["br"], "page or column; left out, a line break"),
    attribute("display", &["equation"], "inline or block, required"),
    attribute("data-list", &["ul", "ol"], "a number from 1: lists of one number are one numbering; left out, a nested list is the next level of the one around it"),
    attribute("data-level", &["ul", "ol"], "the list's level, 1 to 9; left out, its depth"),
    attribute("start", &["ol", "ul"], "the first item's number, from 1; left out, 1"),
    attribute("type", &["ol"], "1, a, A, i or I; left out, 1"),
    attribute("data-format", &["ol", "ul"], "a number format type cannot say (decimalZero)"),
    attribute("data-level-text", &["ol", "ul"], "the number's text, %n standing for level n's number (\"%1.%2.\")"),
    attribute("colspan", &["td", "th"], "how many grid columns the cell spans"),
    attribute("rowspan", &["td", "th"], "how many rows the cell spans"),
    attribute("cellpadding", &["table"], "the padding of its cells, in CSS pixels, as padding in its style; in create only"),
    attribute("src", &["img", "image"], "the image's bytes: data:image/png;base64,... (or jpeg, gif)"),
    attribute("width", &["img", "image"], "in CSS pixels; with one of width and height the other keeps the aspect"),
    attribute("height", &["img", "image"], "in CSS pixels"),
    attribute("alt", &["img", "image"], "the image's description"),
    attribute("lang", &["html"], "read past: a new document has the default language"),
    attribute("first-page", &["section"], "the section's first page has a header and footer of its own"),
    attribute("data-first-page", &["section"], "true: read's form of first-page"),
    attribute("first", &["header", "footer"], "the first page's"),
    attribute("even", &["header", "footer"], "the even pages'"),
    attribute("default", &["header", "footer"], "every other page's; also when left out"),
    attribute("data-kind", &["header", "footer", "opaque"], "first, even or default, read's form of these; on an <opaque> what it stands for"),
    attribute("data-note", &["sup"], "footnote or endnote: this is a reference to the note data-note-id names in the <aside data-notes>"),
    attribute("data-notes", &["aside"], "footnote or endnote: the <aside> holds such notes, a <div data-note-body> each"),
    attribute("data-note-body", &["div"], "footnote or endnote: the <div> is one note's content"),
    attribute("data-note-id", &["sup", "div"], "pairs a new note's reference with its content"),
    attribute("data-ref", &[], "the address of a placeholder or equation; the element is that content"),
    attribute("id", &[], "the element's address"),
    attribute("data-marker", &[], "a list item's marker, as shown"),
    attribute("data-number", &[], "a paragraph's number, as shown"),
    attribute("data-revision", &[], "a tracked change's id"),
    attribute("data-author", &[], "a tracked change's author"),
    attribute("data-format-change", &[], "the text's formatting has a tracked change"),
    attribute("data-break-ins", &[], "the paragraph's mark is a tracked insertion"),
    attribute("data-break-del", &[], "the paragraph's mark is a tracked deletion"),
    attribute("data-comment-start", &[], "a comment's range starts here"),
    attribute("data-comment-end", &[], "a comment's range ends here"),
    attribute("hidden", &[], "on a comment's start or end"),
    attribute("data-field", &[], "a field's instruction"),
    attribute("data-tab", &[], "the text is a tab"),
    attribute("data-loss", &[], "what the markup does not show of the text"),
    attribute("data-box", &[], "a text box: its drawing's placeholder"),
    attribute("data-table", &[], "a table's number"),
    attribute("data-section", &[], "a section's number"),
    attribute("data-paragraph", &[], "a paragraph's number"),
    attribute("data-ord", &[], "a paragraph's place"),
    attribute("data-image-part", &[], "an image's part"),
    attribute("data-image-rid", &[], "an image's relationship"),
    attribute("data-image-width", &[], "an image's width"),
    attribute("data-image-height", &[], "an image's height"),
    attribute("data-image-alt", &[], "an image's description"),
    attribute("data-image-unavailable", &[], "the image cannot be shown"),
    attribute("data-page-width-twips", &[], "a section's page width"),
    attribute("data-page-height-twips", &[], "a section's page height"),
    attribute("data-orientation", &[], "a section's orientation"),
    attribute("data-columns", &[], "a section's number of columns"),
    attribute("data-column-spacing-twips", &[], "the space between a section's columns"),
    attribute("data-column-separator", &[], "a line stands between a section's columns"),
    attribute("data-break-type", &[], "how a section starts"),
    attribute("data-page-number-format", &[], "a section's page number format"),
    attribute("data-page-number-start", &[], "a section's first page number"),
];

/// Property is one row of a style property table.
#[derive(Copy, Clone, Debug)]
pub struct Property {
    pub names: &'static [&'static str],
    pub values: &'static str,
}

/// property is one row of TEXT_PROPERTIES or PARAGRAPH_PROPERTIES.
const fn property(names: &'static [&'static str], values: &'static str) -> Property {
    Property { names, values }
}

/// TEXT_PROPERTIES are the style properties of text, which a paragraph
/// takes for all its text.
#[rustfmt::skip]
pub static TEXT_PROPERTIES: &[Property] = &[
    property(&["font-weight"], "bold, bolder, 600 to 900; normal, 400"),
    property(&["font-style"], "italic, oblique; normal"),
    property(&["text-decoration", "text-decoration-line"], "underline, line-through, both, or none"),
    property(&["vertical-align"], "super, sub or baseline"),
    property(&["color"], "#RRGGBB or #RGB"),
    property(&["font-size"], "in pt or px, a multiple of 0.5pt"),
    property(&["font-family"], "one font's name"),
    property(&["background-color"], "the colour of a highlight Word has; not on a paragraph"),
    property(&["white-space"], "pre-wrap, pre or normal; nothing is stored of it"),
];

/// PARAGRAPH_PROPERTIES are the style properties of a paragraph alone.
#[rustfmt::skip]
pub static PARAGRAPH_PROPERTIES: &[Property] = &[
    property(&["text-align"], "left, right, center or justify"),
    property(&["margin-top", "margin-bottom"], "in pt or px, 0 or more"),
    property(&["margin-left", "margin-right"], "in pt or px"),
    property(&["text-indent"], "in pt or px; below 0 the first line hangs"),
    property(&["line-height"], "a number of lines, or in pt; 0 or more"),
    property(&["break-before"], "page (it starts a new page) or auto (not, whatever its style says); page-break-before with always or auto is the same"),
];

/// known_element is the table's row of element name.
pub(crate) fn known_element(name: &str) -> Option<&'static Element> {
    ELEMENTS.iter().find(|e| e.names.contains(&name))
}

/// takes_attribute reports whether element name may carry attribute attr.
pub(crate) fn takes_attribute(name: &str, attr: &str) -> bool {
    let row = ATTRIBUTES.iter().find(|a| a.name == attr);
    row.is_some_and(|a| a.on.is_empty() || a.on.contains(&name) || shown_on(name, attr))
}

/// shown_on reports the attributes the input reads on some elements that
/// read also writes on others, to describe them: a run's highlight beside
/// its background-color, a placeholder's kind, and a placeholder's own
/// rendering.
fn shown_on(name: &str, attr: &str) -> bool {
    match attr {
        "data-highlight" => name == "span",
        "data-kind" => ["span", "sup", "img", "image"].contains(&name),
        _ => false,
    }
}

/// Fault is a refusal of an element or attribute by name: an operation
/// reports it at its html field's <element> or @attribute.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fault {
    /// at is "<name>" or "@name".
    pub at: String,
    pub msg: String,
}

impl gostd::ErrorValue for Fault {
    fn message(&self) -> String {
        self.msg.clone()
    }
}

/// fault is the Fault at at saying msg.
pub(crate) fn fault(at: impl Into<String>, msg: impl Into<String>) -> gostd::Error {
    gostd::Error::of(Fault {
        at: at.into(),
        msg: msg.into(),
    })
}

/// style_fault is err as the refusal of a style attribute.
pub(crate) fn style_fault(err: gostd::Error) -> gostd::Error {
    fault("@style", err.to_string())
}

/// fault_path is the path of err in the html at field: the element or
/// attribute it names, or None when it names none.
pub fn fault_path(err: &gostd::Error, field: &str) -> Option<String> {
    let attr = err.with_as(|at: &AttrError| format!("{field}@{}", at.attr));
    attr.or_else(|| err.with_as(|f: &Fault| format!("{field}{}", f.at)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// refused is the path and message of input's refusal.
    fn refused(input: &str) -> (String, String) {
        let err = parse_fragment(input, None).err().expect(input);
        (
            fault_path(&err, "html").unwrap_or_default(),
            err.to_string(),
        )
    }

    #[test]
    fn unknown_names_are_refused_where_they_stand() {
        for (input, path) in [
            ("<p><blink>x</blink></p>", "html<blink>"),
            ("<script>x</script>", "html<script>"),
            ("<p foo=1>x</p>", "html@foo"),
            ("<p onclick=x>x</p>", "html@onclick"),
            ("<p data-docx-level=1>x</p>", "html@data-docx-level"),
            ("<p style=\"bogus:1\">x</p>", "html@style"),
            ("<p><b style=\"bogus:1\">x</b></p>", "html@style"),
            ("<p><a href=x>x</a></p>", "html@href"),
        ] {
            assert_eq!(refused(input).0, path, "{input}");
        }
    }

    /// What the document cannot store is refused, not dropped: HTML's own
    /// attributes nothing reads, and a known one on another element.
    #[test]
    fn nothing_is_dropped() {
        for (input, path) in [
            ("<p dir=rtl>x</p>", "html@dir"),
            ("<p lang=fr>x</p>", "html@lang"),
            ("<p><a href=\"#b\" title=t>x</a></p>", "html@title"),
            ("<p width=3>x</p>", "html@width"),
            ("<p start=3>x</p>", "html@start"),
            ("<p><b data-style=\"Strong\">x</b></p>", "html@data-style"),
            ("<p><field instr=PAGE>1</field></p>", "html<field>"),
            ("<p><format pending>x</format></p>", "html<format>"),
        ] {
            assert_eq!(refused(input).0, path, "{input}");
        }
    }

    /// Every element of the table is one the lowering knows, and every
    /// style property one its parser takes.
    #[test]
    fn tables_are_what_the_input_takes() {
        for name in ELEMENTS.iter().flat_map(|e| e.names) {
            for doc in [
                format!("<{name}></{name}>"),
                format!("<p>x<{name}></{name}></p>"),
            ] {
                if let Err(err) = parse_document(&doc, None) {
                    assert!(
                        !err.to_string().contains("unsupported HTML element"),
                        "{doc}: {err}"
                    );
                }
            }
        }
        let known = |err: gostd::Result<()>, name: &str| {
            let text = err.err().map(|e| e.to_string()).unwrap_or_default();
            assert!(!text.contains("CSS property"), "{name}: {text}");
        };
        for name in TEXT_PROPERTIES.iter().flat_map(|p| p.names) {
            known(
                apply_inline_css(Fmt::default(), &format!("{name}:x")).map(|_| ()),
                name,
            );
        }
        for name in PARAGRAPH_PROPERTIES.iter().flat_map(|p| p.names) {
            known(paragraph_properties(&format!("{name}:x")).map(|_| ()), name);
        }
        for name in ATTRIBUTES.iter().flat_map(|a| a.on) {
            assert!(known_element(name).is_some(), "{name}");
        }
    }
}
