use crate::*;
use gostd::Result;
use std::io::Write;
use std::rc::Rc;

/// The keys of what find prints.
const FIND_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &[cli::BASE, cli::NOTES, cli::TRUNCATED],
    keys: &[
        cli::maybe("values_stale", "true when stored values may be out of date"),
        cli::key(
            "matches",
            "the cells that hold the query, each {\"cell\", \"value\"}",
        ),
    ],
}];

/// findCommand is the grammar and help of xlsx find.
pub(crate) fn find_command() -> cli::Command {
    cli::Command {
        name: "find".into(),
        args: strings(&["file.xlsx", "query"]),
        arg_hint: format!(
            "the query is the text to look for: `{}`",
            cli::spell("xlsx", "find <file> <text>")
        ),
        json: true,
        results: FIND_RESULTS,
        summary: "list the cells whose value or formula contains the query".into(),
        flags: vec![
            flag(
                "ignore-case",
                "",
                &[],
                "match letters of either case (simple Unicode case folding)",
            ),
            flag(
                "sheet",
                "sheet:Name",
                &[],
                "search one sheet, Budget or sheet:Budget (default every worksheet, in tab order)",
            ),
            flag(
                "view",
                "view",
                &["values", "formulas"],
                "search the values (default) or the formulas",
            ),
            cli::limit_flag("matches"),
            cli::find_format_flag(),
        ],
        help: r##"Prints {"base", "matches", "notes"}: one entry per cell whose value
(--view values, the default) or formula (--view formulas) contains the
query, as {"cell":"Budget!B2","value":...}, the value as read shows it
(a formula as "=..."). Values match as read prints them: numbers in their
shortest form (1200, 0.5), dates and times as their ISO text
(2024-03-01), booleans as true and false, errors as #N/A. The empty
query matches every cell with a value (or formula). At most --limit
matches (default 10000; 0 is no limit); a cut search has
truncated.after, the last cell matched."##
            .into(),
        ..Default::default()
    }
}

/// runFind is the find handler (chunk 7): --sheet checked by sheetFlag (usage
/// unless sheet:Name or Name); the input read once; --limit; read.Find with --view values (default) or formulas; the
/// result printed as runRead prints.
pub(crate) fn run_find(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let limit = p.limit()?;
    let sheet = sheet_flag(p)?;
    let input = Rc::new(read_input(p)?);
    let req = xlsx_read::FindRequest {
        query: p.args[1].clone(),
        ignore_case: p.has("ignore-case"),
        sheet: sheet_address(&sheet),
        view: view_flag(p, xlsx_model::VIEW_VALUES),
        limit,
    };
    let res = xlsx_read::find(&input, &req, &Default::default())
        .map_err(|err| with_there_at_flag(p, err))?;
    if p.is_text() {
        let texts: Vec<String> = res.matches.iter().map(|m| text_of(&m.value)).collect();
        let cells = res.matches.iter().map(|m| m.cell.as_str());
        return p.write_matches(
            stdout,
            cells.zip(texts.iter().map(String::as_str)),
            res.truncated.as_ref(),
        );
    }
    print(p, stdout, &res)
}

/// The text of a cell's value as find's lines show it: a string without its
/// quotes, anything else as its JSON.
fn text_of(value: &xlsx_read::RawJSON) -> String {
    match gostd::json::parse(&value.0) {
        Ok(gostd::json::Value::String(s)) => s,
        _ => String::from_utf8_lossy(&value.0).into_owned(),
    }
}
