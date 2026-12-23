use std::io::Write;
use std::rc::Rc;

/// The keys of what read prints.
const READ_RESULTS: &[cli::ResultForm] = &[
    cli::ResultForm {
        of: "with --kind document, the default",
        shared: &[cli::BASE, cli::NOTES],
        keys: &[
            cli::key("kind", "\"document\""),
            cli::key("view", "markup, final or original"),
            cli::key("content_type", "\"text/html\", of markup"),
            cli::key(
                "markup",
                "the document as HTML, each paragraph with its address in id",
            ),
            cli::key(
                "sections",
                "the sections in order: page size, margins, columns, headers and footers",
            ),
            cli::key(
                "tables",
                "the tables of the markup: rows, columns, widths and formats",
            ),
            cli::key("styles", "the CSS of the styles that are used, by name"),
            cli::maybe(
                "default_style",
                "the paragraph style of text that names none",
            ),
            cli::maybe("other_styles", "the names of the styles that are not used"),
            cli::maybe("equations", "the equations, by address, when there are any"),
            cli::maybe("comments", "the comment threads, when there are any"),
            cli::maybe("assets", "the images, when there are any"),
            cli::maybe(
                "selections",
                "paragraphs whose text for select is not that of the markup, each [at, text]",
            ),
            cli::maybe(
                "selection_space",
                "what the offsets of comments and selections count in",
            ),
            cli::key(
                "properties",
                "title, author and the other document properties",
            ),
            cli::key(
                "id_repairs_needed",
                "how many paragraphs have an address the file does not hold yet",
            ),
            cli::key("projection_version", "the version of this form"),
        ],
    },
    cli::ResultForm {
        of: "with another --kind",
        shared: &[cli::BASE, cli::NOTES],
        keys: &[
            cli::key("kind", "the kind asked for"),
            cli::maybe(
                "comments",
                "with --kind comments: the threads, each with its anchor and replies",
            ),
            cli::maybe(
                "revisions",
                "with --kind revisions: the tracked changes, each with its author and date",
            ),
            cli::maybe("bookmarks", "with --kind bookmarks: the bookmarks"),
            cli::maybe("styles", "with --kind styles: the styles with their CSS"),
            cli::maybe(
                "assets",
                "with --kind assets: the images, each with its data_url",
            ),
            cli::maybe(
                "selection_space",
                "with comments: what the offsets of an anchor count in",
            ),
            cli::maybe(
                "id_repairs_needed",
                "how many paragraphs have an address the file does not hold yet",
            ),
        ],
    },
];

/// The keys of what find prints.
const FIND_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &[cli::BASE, cli::NOTES],
    keys: &[cli::key(
        "matches",
        "the paragraphs that hold the query, each {\"id\", \"text\"} with index or story",
    )],
}];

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
        results: READ_RESULTS,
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
            cli::format_flag(
                &["json", "text"],
                "json (default), or text: the markup alone",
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
        arg_hint: format!(
            "the query is the text to look for: `{}`",
            cli::spell("docx", "find <file> <text>")
        ),
        json: true,
        results: FIND_RESULTS,
        summary: "list the paragraphs whose text contains the query".into(),
        flags: vec![
            cli::Flag {
                name: "ignore-case".into(),
                help: "match letters of either case".into(),
                ..Default::default()
            },
            view_flag("the text to search (default markup)"),
            cli::find_format_flag(),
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
    if p.is_text() && kind != "document" {
        return Err(cli::err!(
            cli::CODE_USAGE,
            "--format",
            "--format text goes with --kind document"
        )
        .into());
    }
    if p.has("view") && kind != "document" {
        return Err(cli::err!(
            cli::CODE_USAGE,
            "--view",
            "--view goes with --kind document"
        )
        .into());
    }
    let res = docx_read::read(&input, kind, p.get("view"), opt)?;
    if p.is_text()
        && let Some(markup) = res.value.get("markup").and_then(|m| m.as_str())
    {
        return p.write_text(stdout, &format!("{markup}\n"));
    }
    write_result(p, stdout, res)
}

/// text_of is the string member of entry, "" when it has none.
fn text_of<'a>(entry: &'a gostd::json::Value, member: &str) -> &'a str {
    let value = entry.as_object().and_then(|o| o.get(member));
    value.and_then(|v| v.as_str()).unwrap_or_default()
}

/// runFind searches the named document for paragraphs containing the query
/// and writes them as JSON, or as lines with --format text.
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
    let res = docx_read::find(&input, &p.args[1], p.has("ignore-case"), view, opt)?;
    if p.is_text() {
        let matches = res.value.get("matches").and_then(|m| m.as_array());
        let lines = matches.into_iter().flatten();
        let line = |m| (text_of(m, "id"), text_of(m, "text"));
        return p.write_matches(stdout, lines.map(line), None);
    }
    write_result(p, stdout, res)
}
