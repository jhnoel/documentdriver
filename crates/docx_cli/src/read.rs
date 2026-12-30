use crate::result_keys;
use std::io::Write;
use std::rc::Rc;

/// AROUND is how many paragraphs --around shows without --limit.
const AROUND: usize = 21;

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
        results: result_keys::READ_RESULTS,
        summary: "show the document, or one kind of thing in it".into(),
        flags: vec![
            cli::Flag {
                name: "kind".into(),
                value: "kind".into(),
                enum_: docx_read::KINDS.iter().map(|k| k.to_string()).collect(),
                hint: format!(
                    "without --kind, `{}` shows the whole document; with --format text, its markup alone",
                    cli::spell("docx", "read <file>")
                ),
                help: "what to list (default document)".into(),
                ..Default::default()
            },
            view_flag(
                "the text with tracked changes shown (markup, the default), accepted (final) or rejected (original)",
            ),
            cli::limit_flag("paragraphs of the document, or entries of another --kind"),
            cli::Flag {
                name: "offset".into(),
                value: "n".into(),
                help: "leave out the first n of them, for the next page (default 0)".into(),
                ..Default::default()
            },
            cli::Flag {
                name: "around".into(),
                value: "address".into(),
                help: format!(
                    "the paragraphs around this one (a paragraph's or a table's address), {AROUND} or --limit of them"
                ),
                ..Default::default()
            },
            cli::Flag {
                name: "ids".into(),
                help: "give each paragraph, table, row and cell its address, as id".into(),
                ..Default::default()
            },
            cli::Flag {
                name: "layout".into(),
                help: "show layout too: spacing, right indents, widths, borders and padding".into(),
                ..Default::default()
            },
            cli::format_flag(
                &["json", "text"],
                "json (default), or text: the markup alone",
            ),
        ],
        help: [
            "Prints the document as JSON: markup (HTML), and the tables, sections,
equations and comments the markup refers to. --kind lists one kind of thing
instead: sections, tables, comments, revisions, bookmarks, styles or
assets. Read never writes.

The markup names a paragraph's style with data-style (none for the
default one) and a character style on its span, and shows direct
formatting only where it differs from what the style gives: text without
any looks as its style says. --kind styles has what each style looks like.

Layout is left out: the spacing, line height and right indent of paragraphs,
and everything but the colours of tables, rows and cells. --layout shows it
too. Sent back in a plan, markup without it leaves it as it is.

--ids adds the addresses operations take: id on each paragraph, table, row
and cell. ",
            &cli::spell("docx", "find"),
            " gives them for a text too, and an edit of
a text found once needs none. A header, footer or note paragraph whose id
the file does not store has none.

--limit n keeps the first n paragraphs of the markup, headers and table
cells counted, and the tables, equations, selections, images and comments
that belong to them; sections are the whole document's. --offset n starts
after the first n; page says which of how many are shown. A page that
starts inside a table row has the cells from there on. With another --kind
they count its entries.

A text box's paragraphs are in an <aside data-box> after the section (or
the header, footer or note) that holds it. data-box is the placeholder of
the drawing. A text box Word stores in two forms is shown once; a note
says where the two read differently.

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
        results: result_keys::FIND_RESULTS,
        summary: "list the paragraphs whose text contains the query".into(),
        flags: vec![
            cli::Flag {
                name: "ignore-case".into(),
                help: "match letters of either case (simple Unicode case folding)".into(),
                ..Default::default()
            },
            cli::limit_flag("matches"),
            cli::find_format_flag(),
        ],
        help: [
            r#"Prints {"base", "matches", "notes"}: one entry per paragraph whose text
contains the query, as {"at", "text"}: its address and its whole text as it
stands, tracked changes accepted. text.replace at that address takes the
query, spelled as text shows it, as select. After "30 days" is found at 0A1B2C3D:
  {"ops": [{"op": "text.replace", "at": "0A1B2C3D", "select": "30 days", "with": "60 days"}]}
"#,
            &plan::not_replaceable_help("docx"),
            r#"With "change_mode": "direct" text in a tracked change or a comment is
refused too.
Matches in the body come first and have index, the paragraph's place in it;
then those of its text boxes, then headers and footers, then footnotes and
endnotes, which have story (text_box, header, footer, footnote, endnote).
Headers and footers are those the sections use, each once, in section
order; notes those the text refers to, in that order. Comments are not
searched. In text an equation, image or other object is one character,
U+FFFC, and its own content is not searched; a text.replace across one keeps
that character in with. The empty query matches every paragraph with text."#,
        ]
        .concat(),
        ..Default::default()
    }
}

/// cut is where --limit cut a result, None when it did not.
fn cut(res: &docx_read::ReadResult) -> Option<cli::Truncated> {
    let cut = res.value.get("truncated")?;
    let after = cut.get("after").and_then(|a| a.as_str());
    Some(cli::Truncated::after(after.unwrap_or_default()))
}

/// page_line is the last line of a read as text that shows a page of the
/// document: which paragraphs, of how many, and how to read on.
fn page_line(res: &docx_read::ReadResult) -> String {
    let number = |key| {
        let page = res.value.get("page")?;
        page.get(key).and_then(|n| n.as_int())
    };
    let (Some(offset), Some(count), Some(total)) =
        (number("offset"), number("count"), number("total"))
    else {
        return String::new();
    };
    let end = offset + count;
    let shown = match count {
        0 => "no paragraphs".to_string(),
        _ => format!("paragraphs {} to {end}", offset + 1),
    };
    let next = match end < total {
        true => format!("; --offset {end} reads on"),
        false => String::new(),
    };
    format!("<!-- {shown} of {total}{next} -->\n")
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
    let limit = p.limit()?;
    let offset = p.whole("offset", 0)?;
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
    for flag in ["ids", "around", "layout"] {
        if p.has(flag) && kind != "document" {
            let flag = format!("--{flag}");
            return Err(
                cli::err!(cli::CODE_USAGE, &flag, "{flag} goes with --kind document").into(),
            );
        }
    }
    if p.has("around") && p.has("offset") {
        return Err(cli::err!(
            cli::CODE_USAGE,
            "--around",
            "--around and --offset exclude each other"
        )
        .into());
    }
    let mut res = docx_read::read(&input, kind, p.get("view"), opt)?;
    let count = match usize::try_from(limit) {
        Ok(0) | Err(_) => usize::MAX,
        Ok(n) => n,
    };
    let window = if p.has("around") {
        let at = p.get("around");
        let n = if p.has("limit") { count } else { AROUND };
        docx_read::around(&res, at, n).ok_or_else(|| {
            cli::err!(
                cli::CODE_NOT_FOUND,
                "--around",
                "the document shows nothing with the address {}",
                gostd::fmt::q(at)
            )
        })?
    } else {
        docx_view::Window {
            offset: offset as usize,
            count,
        }
    };
    docx_read::page(&mut res, kind, window);
    if !p.has("ids") {
        docx_read::hide_ids(&mut res);
    }
    if !p.has("layout") {
        docx_read::hide_layout(&mut res);
    }
    if p.is_text()
        && let Some(markup) = res.value.get("markup").and_then(|m| m.as_str())
    {
        let mut text = format!("{markup}\n");
        if res.value.contains_key("left_out") {
            text += "<!-- layout left out; --layout shows it -->\n";
        }
        text += &page_line(&res);
        return p.write_text(stdout, &text);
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
    let limit = p.limit()?;
    let input = Rc::new(read_file(&p.args[0])?);
    let req = docx_read::FindRequest {
        query: p.args[1].clone(),
        ignore_case: p.has("ignore-case"),
        limit,
    };
    let res = docx_read::find(&input, &req, opt)?;
    if p.is_text() {
        let matches = res.value.get("matches").and_then(|m| m.as_array());
        let lines = matches.into_iter().flatten();
        let line = |m| (text_of(m, "at"), text_of(m, "text"));
        return p.write_matches(stdout, lines.map(line), cut(&res).as_ref());
    }
    write_result(p, stdout, res)
}
