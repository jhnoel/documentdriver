use crate::*;
use gostd::Result;
use std::io::Write;

/// The keys of what find prints.
const FIND_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &[cli::BASE, cli::NOTES, cli::TRUNCATED],
    keys: &[cli::key(
        "matches",
        "the texts that hold the query, each {\"at\", \"text\"}",
    )],
}];

/// findCommand is the grammar and help of vsdx find.
pub(crate) fn find_command() -> cli::Command {
    let help = r#"Prints {"base", "matches", "notes"}: one entry per shape whose text, or
shape data row whose value, contains the query, as {"at", "text"}. A
shape that shows its master's text matches on it. text.replace at that
address takes the query, spelled as text shows it, as select. After
"Q3 plan" is found at page0/s5:
  {"ops": [{"op": "text.replace", "at": "page0/s5", "select": "Q3 plan", "with": "Q4 plan"}]}
A match with not_replaceable is one text.replace refuses, and why: it
touches a field, a line_break or a paragraph_break, or is the text of a
container (a list or a callout too), a picture or an object of kind
other, or is shape_data (prop.set writes that). A cut search has
truncated.after, the last match returned."#
        .to_string();
    cli::Command {
        name: "find".into(),
        args: vec!["drawing.vsdx".into(), "query".into()],
        arg_hint: format!(
            "the query is the text to look for: `{}`",
            cli::spell("vsdx", "find <file> <text>")
        ),
        flags: vec![
            cli::Flag {
                name: "ignore-case".into(),
                help: "match letters of either case (simple Unicode case folding)".into(),
                ..Default::default()
            },
            cli::Flag {
                name: "page".into(),
                value: "pageN".into(),
                help: "search one page (default every page, in stored order)".into(),
                ..Default::default()
            },
            cli::limit_flag("matches"),
            cli::find_format_flag(),
        ],
        json: true,
        results: FIND_RESULTS,
        summary: "list the shapes and shape data whose text contains the query".into(),
        help,
        ..Default::default()
    }
}

/// runFind is the find handler (chunk C1):
/// --page checked as read checks it (checkPageValue: a value that is not a
/// page address is usage), read.Find, the result through cli.Marshal.
pub(crate) fn run_find(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let limit = p.limit()?;
    if p.has("page") {
        check_page_value(&p.args[0], p.get("page"), "--page", vsdx_vsd::KIND_PAGE)?;
    }
    let input = read_input(&p.args[0])?;
    let req = vsdx_read::FindRequest {
        query: p.args[1].clone(),
        ignore_case: p.has("ignore-case"),
        page: p.get("page").to_string(),
        limit,
        ..Default::default()
    };
    let res = vsdx_read::find(&input, &cli::hash(&input), &req).map_err(invalid_document)?;
    if p.is_text() {
        let lines = res.matches.iter().map(|m| (m.at.as_str(), m.text.as_str()));
        return p.write_matches(stdout, lines, res.truncated.as_ref());
    }
    p.write_result(stdout, &cli::marshal(&res)?)
}
