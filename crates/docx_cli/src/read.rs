use crate::help_rows::result;
use crate::result_keys::{FIND, READ, READ_KINDS};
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

/// limit_flag is --limit, with its help.
fn limit_flag(help: &str) -> cli::Flag {
    cli::Flag {
        name: "limit".into(),
        value: "n".into(),
        help: help.into(),
        ..Default::default()
    }
}

/// plain_flag is --plain, with its help.
fn plain_flag(help: &str) -> cli::Flag {
    cli::Flag {
        name: "plain".into(),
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
            limit_flag(
                "at most n paragraphs of the document, or entries of another --kind (default 0, no limit)",
            ),
            plain_flag("print the markup alone, not JSON"),
        ],
        help: [
            "Prints the document as JSON: markup (HTML, with each paragraph's address
in its id), and the tables, sections, styles, equations and comments the
markup refers to. --kind lists one kind of thing instead: comments,
revisions, bookmarks, styles or assets. Read never writes.

A text box's paragraphs are in an <aside data-box> after the section (or
the header, footer or note) that holds it, each with its id. data-box is
the placeholder of the drawing.

The markup shows direct formatting, and names paragraph and character
styles with data-style. A header, footer or note paragraph whose id the
file does not store has none. A text box Word stores in two forms is
shown once; a note says where the two read differently.

--limit n keeps the first n paragraphs of the markup, headers and table
cells counted, and the tables, equations, selections, images and comments
that belong to them; sections and styles are the whole document's. With
another --kind it keeps the first n entries.

read is a projection of the package's XML. Each paragraph's id is its
address in the XML: ",
            &cli::spell("docx", "xml <file> <id>"),
            " prints that <w:p> as the file
holds it, and ",
            &cli::spell("docx", "xml <file>"),
            " lists the parts.",
            &result("result (a key with nothing to say is left out):", READ),
            &result(
                "result with another --kind (and base, kind, notes):",
                READ_KINDS,
            ),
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
        summary: "list the paragraphs whose text contains the query".into(),
        flags: vec![
            cli::Flag {
                name: "ignore-case".into(),
                help: "match letters of either case (simple Unicode case folding)".into(),
                ..Default::default()
            },
            limit_flag("at most n matches (default 10000; 0 is no limit)"),
            plain_flag(
                r"print a line per match instead of JSON: at, tab, text (\\, \t, \n and \r escaped)",
            ),
        ],
        help: [
            r#"Prints {"base", "matches", "notes"}: one entry per paragraph whose text
contains the query, as {"at", "text"}: its address and its whole text as it
stands, tracked changes accepted. text.replace at that address takes the
query, spelled as text shows it, as select. After "30 days" is found at 0A1B2C3D:
  {"ops": [{"op": "text.replace", "at": "0A1B2C3D", "select": "30 days", "with": "60 days"}]}
A match with not_replaceable is one text.replace refuses, and why: it touches a
ruby, a field, a drawing, a note, a content_control or alternate_content
(stored in several forms), crosses the edge of a comment or of a text
direction, or is unreadable, in content no operation edits. With "change_mode": "direct" text in a tracked
change or a comment is refused too.
Matches in the body come first and have index, the paragraph's place in it;
then those of its text boxes, then headers and footers, then footnotes and
endnotes, which have story (text_box, header, footer, footnote, endnote).
Headers and footers are those the sections use, each once, in section
order; notes those the text refers to, in that order. Comments are not
searched. In text an equation, image or other object is one character,
U+FFFC, and its own content is not searched; a text.replace across one keeps
that character in with. The empty query matches every paragraph with text."#,
            &result("result:", FIND),
        ]
        .concat(),
        ..Default::default()
    }
}

/// limit reads --limit: default when absent, 0 for
/// none; a usage error unless it is a decimal integer from 0 to 1<<31-1
/// without sign or spaces, as in the other formats.
fn limit(p: &cli::Parsed, default: i64) -> gostd::Result<i64> {
    if !p.has("limit") {
        return Ok(default);
    }
    const MOST: i64 = (1 << 31) - 1;
    let s = p.get("limit");
    if ascii::digits(s)
        && let Ok(n) = s.parse::<i64>()
        && n <= MOST
    {
        return Ok(n);
    }
    Err(cli::err!(
        cli::CODE_USAGE,
        "--limit",
        "--limit must be a decimal integer from 0 to {MOST}"
    )
    .into())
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

/// checkPlain refuses --plain with a flag that shapes the JSON it replaces.
fn check_plain(p: &cli::Parsed) -> gostd::Result<()> {
    if p.has("plain") && p.has("pretty") {
        return Err(cli::err!(
            cli::CODE_USAGE,
            "--plain",
            "--plain does not go with --pretty: its output is not JSON"
        )
        .into());
    }
    Ok(())
}

/// writePlain writes the text --plain prints.
fn write_plain(stdout: &mut dyn Write, text: &str) -> gostd::Result<()> {
    stdout
        .write_all(text.as_bytes())
        .map_err(|err| cli::err!(cli::CODE_IO, "", "write the result: {err}").into())
}

/// runRead reads the named document and writes its JSON result.
pub(crate) fn run_read(
    p: &cli::Parsed,
    stdout: &mut dyn Write,
    opt: &docx_read::Options,
) -> gostd::Result<()> {
    check_plain(p)?;
    let limit = limit(p, 0)?;
    let input = Rc::new(read_file(&p.args[0])?);
    let kind = if p.has("kind") {
        p.get("kind")
    } else {
        "document"
    };
    if p.has("plain") && kind != "document" {
        return Err(cli::err!(
            cli::CODE_USAGE,
            "--plain",
            "--plain goes with --kind document"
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
    let mut res = docx_read::read(&input, kind, p.get("view"), opt)?;
    docx_read::limit(&mut res, kind, limit);
    if p.has("plain")
        && let Some(markup) = res.value.get("markup").and_then(|m| m.as_str())
    {
        write_plain(stdout, markup)?;
        return write_plain(stdout, "\n");
    }
    write_result(p, stdout, res)
}

/// text_of is the string member of entry, "" when it has none.
fn text_of<'a>(entry: &'a gostd::json::Value, member: &str) -> &'a str {
    let value = entry.as_object().and_then(|o| o.get(member));
    value.and_then(|v| v.as_str()).unwrap_or_default()
}

/// plainMatches are find's matches as --plain prints them: a line each, its
/// address, a tab and its text, whose
/// backslashes, tabs and line ends are written as in a JSON string.
fn plain_matches(res: &docx_read::ReadResult) -> String {
    let mut b = String::new();
    let matches = res.value.get("matches").and_then(|m| m.as_array());
    for entry in matches.into_iter().flatten() {
        b.push_str(text_of(entry, "at"));
        b.push('\t');
        for c in text_of(entry, "text").chars() {
            match c {
                '\\' => b.push_str(r"\\"),
                '\t' => b.push_str(r"\t"),
                '\n' => b.push_str(r"\n"),
                '\r' => b.push_str(r"\r"),
                c => b.push(c),
            }
        }
        b.push('\n');
    }
    b
}

/// runFind searches the named document for paragraphs containing the query
/// and writes them as JSON, or as lines with --plain.
pub(crate) fn run_find(
    p: &cli::Parsed,
    stdout: &mut dyn Write,
    opt: &docx_read::Options,
) -> gostd::Result<()> {
    check_plain(p)?;
    let limit = limit(p, docx_read::DEFAULT_LIMIT)?;
    let input = Rc::new(read_file(&p.args[0])?);
    let req = docx_read::FindRequest {
        query: p.args[1].clone(),
        ignore_case: p.has("ignore-case"),
        limit,
    };
    let res = docx_read::find(&input, &req, opt)?;
    if p.has("plain") {
        return write_plain(stdout, &plain_matches(&res));
    }
    write_result(p, stdout, res)
}
