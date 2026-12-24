use docx_html::INDENT_CHARS_ATTR;

/// Scope is what create builds and what it refuses, for `docx help create`
/// (the command's help is its introduction followed by Scope). TestScope
/// builds every family it lists and checks every refusal path it lists.
pub fn scope() -> String {
    let (assets, help) = (
        cli::spell("docx", "read --kind assets"),
        cli::spell("docx", "help html"),
    );
    format!(
        r#"Builds: paragraphs, headings (h1 to h6, or <p class> naming a style of
the new document: Normal, Title, Quote, Heading1 to Heading6), paragraph
CSS (text-align, margins, text-indent, line-height) and {INDENT_CHARS_ATTR}
(indents in characters), inline content (formatted runs, links, line
breaks, tabs, equations, page-number and page-count fields), lists
(<ol start type>, <ul>, nested; data-list, data-level, data-format and
data-level-text as read shows them: the lists of one data-list are one
numbering, its number the data-list, continuing from list to list,
data-level its level and data-level-text its level's number text; a
list without data-list in an item of another is the next level of that
list's numbering, or a numbering of its own where that level has
another format or would not continue with its start; any other list
without data-list takes the lowest number no data-list names, and one
without data-level-text has the template's; a level of a numbering no
list of its data-list is at takes the kind of the data-list's first
list (a bullet, or its number format), that kind's template text and
start 1; in a level text, % and one digit n stands for level
n's number, so %10 is level 1's number and a 0; data-marker is derived
from the level text and ignored), sections
(<section/>, <section first-page/>) with their headers and footers
(<header>, <header first>, <header even>, likewise <footer>), and
tables (<table> <tr> <td> <th>, colspan, rowspan, nested tables, and
the style of a table, row or cell: {help}
lists its properties and which element takes each), and images
(<img src="data:image/png|jpeg|gif;base64,..." width height alt>, in
CSS pixels; with neither size the image's own, with one its aspect), and
footnotes and endnotes (<footnote>, <endnote>, inline in a body
paragraph or table cell; its content, inline content without an image,
is the note's text: a reference where it stands and a note in the
"footnote text" or "endnote text" style). A
top-level <equation display="block"> is a paragraph of its own.

read's markup of a whole document is accepted unchanged: its <section>
wrappers and derived attributes (ids, data-section, the page
attributes, data-ref on an equation or a page field, and data-marker) are
ignored. An
image read shows is an asset address (src="assets/i1.png"): put the
asset's data_url from {assets} in src.

Refused, with nothing written (invalid_operation; path names what is
refused):
  html<img>                an image whose src is not a data: URL of a
                           PNG, JPEG or GIF (read's asset address
                           among them), or whose bytes are not that image
  html<footnote>           a footnote in a header or footer, or inside
                           a footnote's or an endnote's content
  html<endnote>            likewise an endnote
  html@data-comment-start  a comment's marker (likewise data-comment-end)
  html@data-style          a span's data-style that names no character
                           style of the new document
  html@class               a class that names no style of the new document
  html@data-style          likewise a data-style (read's form of class)
  html@style               a table, row or cell style Word does not store;
                           run CSS on a paragraph with no content
  html@{INDENT_CHARS_ATTR}  a value that is not left, right and
                           first-line in characters, or an indent CSS
                           also gives
  html@data-level          a level that is not 1 to 9
  html@data-list           a value that is not a decimal from 1 to
                           2147483647, or lists of one data-list with
                           different formats at one level
  html@data-level-text     a % other than %1 up to the list's own level
                           (%0, a deeper level, a % before no digit or
                           at the end), a character a document cannot
                           store, or lists of one data-list with
                           different level texts at one level
  html@data-format         a value that is not a number format, bullet on
                           an <ol>, a number format on a <ul>, or one
                           type contradicts
  html@start               a list continuing its data-list whose start is
                           not the number it continues with
  html                     a placeholder read wrote (data-ref) for
                           content HTML cannot express; and the rest:
                           revision markup (<ins>, <del>,
                           data-break-ins, data-break-del,
                           data-format-change),
                           list markers (data-num), a class on <h1>..<h6>,
                           a list item of several paragraphs, text or an
                           inline equation outside a paragraph, a field
                           other than page-number and page-count, a link
                           in a link, table structure out of place or
                           wider than 63 grid columns, HTML that does not
                           parse (strict HTML5: {help}), and no
                           paragraph at all."#
    )
}
