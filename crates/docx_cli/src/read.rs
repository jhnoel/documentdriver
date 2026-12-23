use std::io::Write;
use std::rc::Rc;

/// VIEWS are the values of --view.
pub(crate) const VIEWS: [&str; 3] = ["markup", "final", "original"];

/// view_flag is --view, with its help.
fn view_flag(help: &str) -> cli::Flag {
    cli::Flag {
        name: "view".into(),
        value: "view".into(),
        enum_: VIEWS.map(String::from).into(),
        help: help.into(),
        ..Default::default()
    }
}

/// readCommand is the grammar and help of docx read.
pub(crate) fn read_command() -> cli::Command {
    cli::Command {
        name: "read".into(),
        args: vec!["file.docx".into()],
        json: true,
        summary: "show the document, or one kind of thing in it".into(),
        flags: vec![
            cli::Flag {
                name: "kind".into(),
                value: "kind".into(),
                enum_: docx_read::KINDS.iter().map(|k| k.to_string()).collect(),
                help: "what to list (default document)".into(),
                ..Default::default()
            },
            view_flag(
                "the text with tracked changes shown (markup, the default), accepted (final) or rejected (original)",
            ),
        ],
        help: [
            "Prints the document as JSON: markup (HTML, with each paragraph's address
in its id), and the tables, sections, styles, equations and comments the
markup refers to. --kind lists one kind of thing instead: comments,
revisions, bookmarks, styles or assets. Every result starts with base,
the file's hash, and has notes: the parts that could not be read. Read
never writes.

A text box's paragraphs are in an <aside data-box> after the section (or
the header, footer or note) that holds it, each with its id. data-box is
the placeholder of the drawing.

selections.paragraphs lists [at, selectable_text] pairs: the body's in document order,
then those of text boxes, headers, footers, footnotes and endnotes, in find's order.
sections carries page layout. A story with explicit=false is inherited.
same_as_row points to an earlier row layout in this table (1-based).
Each row retains its own text and addresses in markup.
A cell's properties are inline or a zero-based index into cell_properties.
HTML retains direct formatting and names paragraph and character styles
with data-style. --kind styles lists their resolved CSS.

read is a projection of the package's XML. Each paragraph's id is its
address in the XML: ",
            &cli::spell("docx", "xml <file> <id>"),
            " prints that <w:p> as the file
holds it, and ",
            &cli::spell("docx", "xml <file>"),
            " lists the parts.",
        ]
        .concat(),
        ..Default::default()
    }
}

/// findCommand is the grammar and help of docx find.
pub(crate) fn find_command() -> cli::Command {
    cli::Command {
        name: "find".into(),
        args: vec!["file.docx".into(), "query".into()],
        json: true,
        summary: "list the paragraphs whose text contains the query".into(),
        flags: vec![
            cli::Flag {
                name: "ignore-case".into(),
                help: "match letters of either case".into(),
                ..Default::default()
            },
            view_flag("the text to search (default markup)"),
        ],
        help: r#"Prints {"base", "matches", "notes"}: one entry per paragraph whose text
contains the query, with its address (id), its text in the view and, only when different,
selectable_text. Use selectable_text when present (even if empty), otherwise
text, for select. The empty query matches
every paragraph. Body matches come first, then those of its text boxes,
then headers and footers, then footnotes and endnotes; those have "story"
(text_box, header, footer, footnote, endnote) and no index."#
            .into(),
        ..Default::default()
    }
}

/// readFile reads the document at the path the caller gave.
pub(crate) fn read_file(path: &str) -> gostd::Result<Vec<u8>> {
    docx_apply::read_input(path)
        .map_err(|err| cli::err!(cli::CODE_IO, "", "read the document: {err}").into())
}

/// writeResult encodes a read result as JSON and writes it to stdout.
pub(crate) fn write_result(
    p: &cli::Parsed,
    stdout: &mut dyn Write,
    res: docx_read::ReadResult,
) -> gostd::Result<()> {
    let out = docx_read::encode_result(res, p.has("pretty"))?;
    // encode_result lays the result out, so it is not indented again.
    cli::write_json(&mut p.result(stdout), out.as_bytes(), false)
}

/// runRead reads the named document and writes its JSON result.
pub(crate) fn run_read(
    p: &cli::Parsed,
    stdout: &mut dyn Write,
    opt: &docx_read::Options,
) -> gostd::Result<()> {
    let input = Rc::new(read_file(&p.args[0])?);
    let kind = if p.has("kind") {
        p.get("kind")
    } else {
        "document"
    };
    if p.has("view") && kind != "document" {
        return Err(cli::err!(
            cli::CODE_USAGE,
            "--view",
            "--view goes with --kind document"
        )
        .into());
    }
    write_result(
        p,
        stdout,
        docx_read::read(&input, kind, p.get("view"), opt)?,
    )
}

/// runFind searches the named document for paragraphs containing the query and writes JSON.
pub(crate) fn run_find(
    p: &cli::Parsed,
    stdout: &mut dyn Write,
    opt: &docx_read::Options,
) -> gostd::Result<()> {
    let input = Rc::new(read_file(&p.args[0])?);
    let view = if p.has("view") {
        p.get("view")
    } else {
        "markup"
    };
    write_result(
        p,
        stdout,
        docx_read::find(&input, &p.args[1], p.has("ignore-case"), view, opt)?,
    )
}
