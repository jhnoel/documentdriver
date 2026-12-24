//! `docx help html`: the dialect of docx markup, its lists printed from
//! the tables the HTML input is checked against.

use crate::help_rows::{fill, row, section};
use docx_build::{Scope, TABLE_PROPERTIES};
use docx_html::{ATTRIBUTES, ELEMENTS, PARAGRAPH_PROPERTIES, Place, TEXT_PROPERTIES};

/// INTRO is the page before its lists.
const INTRO: &str = "writes the document as HTML in markup; a plan writes content in html. The input is HTML5: end tags HTML makes optional may be left out, <br> needs no slash, attribute values need no quotes, named character references work. Whatever the document cannot store is refused, never dropped: an element, attribute or style property not listed here (the error's path names it: ops[0].html<blink>, ops[0].html@dir, ops[0].html@style), an attribute on an element it says nothing on, an end tag with nothing to close, an element left open, a comment.";

/// REST is the page after its lists.
const REST: &str = r#"
What an html value holds. A paragraph's (paragraph.replace;
paragraph.insert, each value or list item) is one <p> or <h1>..<h6> as
read shows it, whose style and paragraph CSS become the paragraph's, or
bare inline content, the content alone; two paragraphs in one value are
refused: use the list form. text.insert's is text, <br>, <footnote> and
<endnote> only. header.set and footer.set take whole paragraphs and
lists, and the tables they have as read shows them. create takes a whole
document; there a top-level <equation display="block"> is a paragraph of
its own.

Text. A <span data-style> takes the character style; formatting written
inside it or in its style wins over the style's. U+00AD (&shy;) is Word's
optional hyphen and U+2011 its non-breaking hyphen. An href is split at
its last # into the address and a place in it.

Notes. read shows a note's reference as <sup data-note data-note-id
data-ref> and its content in <aside data-notes>, a <div data-note-body
data-note-id> of paragraphs each. Send the <sup> back to keep the note;
edit its text with the text operations at its paragraphs' ids. A new note
is a <footnote> or <endnote> where its reference stands, holding inline
content without an image or a note; or, for several paragraphs, read's
form without data-ref: the <sup>, and after the paragraph its <aside>
(create takes tables in it too). The first paragraph of such a note opens
with its mark, <opaque data-kind="note-mark"></opaque>. New notes go in
body paragraphs only: create, paragraph.insert, paragraph.replace,
text.insert; not in a header, footer, text box, comment, note or
table.insert cell (invalid_operation at html<footnote>).

Placeholders. Content the HTML cannot edit (a drawing, a chart, an
object, a symbol, a note reference, a field, a content control, a ruby,
alternate content, an unknown element) carries its address in data-ref,
0A1B2C3D/opaque:N (opaque:N in a header or footer, counted across it): on
its rendering where read has one (<img>, <sup data-note>, <span
data-field>, <span data-kind> around the text of a content control or a
ruby), else as an empty <opaque data-ref data-kind>. Sent back, any
element with that data-ref is that content, kept byte for byte and moved
where the html puts it; its text and other attributes cannot be edited
there. A data-ref that names nothing in the content being replaced is
not_found. A replace or set whose html leaves out a placeholder or equation
of the content it replaces is refused unless its delete lists the
address.

Text boxes. read shows a text box in <aside data-box> after the section
that holds its drawing; edit its paragraphs by their ids. Word stores a
text box twice, and an edit is written to both copies.
"#;

/// html_help is `docx help html`.
pub(crate) fn html_help() -> String {
    let mut out = "HTML in docx results and plans.\n\n".to_string();
    let intro = format!("{} {INTRO}", cli::spell("docx", "read"));
    fill(&mut out, "", 0, &intro);
    for (place, title) in [
        (Place::Paragraph, "Paragraphs, in every html value:"),
        (Place::Text, "Text, in a paragraph or alone:"),
        (
            Place::Blocks,
            "Around paragraphs, in create, header.set and footer.set:",
        ),
        (
            Place::Document,
            "In create only (tables of a document: table.insert, table.format, row.format, cell.format):",
        ),
        (
            Place::Shown,
            "Written by read, and taken back only as read shows them:",
        ),
    ] {
        section(&mut out, title);
        for e in ELEMENTS.iter().filter(|e| e.place == place) {
            row(&mut out, &tags(e.names), e.doc);
        }
    }
    section(&mut out, "Attributes the input reads:");
    for a in ATTRIBUTES.iter().filter(|a| !a.on.is_empty()) {
        let on = if a.name == "style" {
            "the elements above that format".to_string()
        } else {
            tags(a.on)
        };
        row(&mut out, a.name, &format!("{on}: {}", a.doc));
    }
    section(
        &mut out,
        "Attributes read writes to describe the document. The input ignores them (but data-ref): send them back or leave them out:",
    );
    for a in ATTRIBUTES.iter().filter(|a| a.on.is_empty()) {
        row(&mut out, a.name, a.doc);
    }
    section(&mut out, "Style properties of text and of a paragraph:");
    for p in TEXT_PROPERTIES {
        row(&mut out, &p.names.join(", "), p.values);
    }
    section(&mut out, "Style properties of a paragraph only:");
    for p in PARAGRAPH_PROPERTIES {
        row(&mut out, &p.names.join(", "), p.values);
    }
    section(
        &mut out,
        "Style properties of a table, row or cell, in create:",
    );
    for p in TABLE_PROPERTIES {
        let on: Vec<_> = p.on.iter().map(|&sc| scope_tag(sc)).collect();
        let text = format!("{}: {}", tags(&on), p.values);
        row(&mut out, &p.names.join(", "), &text);
    }
    out.push_str(INSIDE_BORDERS);
    out.push_str(REST);
    out
}

/// INSIDE_BORDERS says where read shows the borders CSS has no property of.
const INSIDE_BORDERS: &str = r#"
A table's borders between its cells have no style property. read shows them
beside the markup, in tables[].properties.tbl_borders (inside_h, inside_v);
table.format sets them.
"#;

/// scope_tag is the element of a table style's scope.
fn scope_tag(sc: Scope) -> &'static str {
    match sc {
        Scope::Table => "table",
        Scope::Row => "tr",
        Scope::Cell => "td",
    }
}

/// tags writes element names as tags, the headings as a range.
fn tags(names: &[&str]) -> String {
    let all = names.iter().map(|n| format!("<{n}>"));
    let all = all.collect::<Vec<_>>().join(" ");
    all.replace("<h1> <h2> <h3> <h4> <h5> <h6>", "<h1>..<h6>")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::help_rows::WIDTH;

    /// The page names every element, attribute and property the input
    /// takes, on lines a terminal holds.
    #[test]
    fn the_page_lists_the_tables() {
        let page = html_help();
        for name in ELEMENTS.iter().flat_map(|e| e.names) {
            let heading = name.len() == 2 && name.starts_with('h');
            assert!(heading || page.contains(&format!("<{name}>")), "{name}");
        }
        for a in ATTRIBUTES {
            assert!(page.contains(&format!("\n  {}", a.name)), "{}", a.name);
        }
        let text = TEXT_PROPERTIES.iter().chain(PARAGRAPH_PROPERTIES);
        let names = text.flat_map(|p| p.names);
        for name in names.chain(TABLE_PROPERTIES.iter().flat_map(|p| p.names)) {
            assert!(page.contains(name), "{name}");
        }
        for line in page.lines() {
            assert!(line.chars().count() <= WIDTH, "{line}");
        }
    }
}
