use crate::*;
use gostd::Result;
use std::io::Write;
use std::rc::Rc;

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
            flag(
                "limit",
                "n",
                &[],
                "at most n matches (default 10000; 0 is no limit)",
            ),
        ],
        help: r##"Prints {"base", "matches", "notes"}: one entry per cell whose value
(--view values, the default) or formula (--view formulas) contains the
query, as {"at":"Budget!B2","text":"Item","value":"Item"}: the text the
query was found in, and the value as read shows it (a formula as "=...").
not_replaceable says why text.replace would not change the text:
{REASONS}
Values match as read prints them: numbers in their shortest form (1200,
0.5), dates and times as their ISO text (2024-03-01), booleans as true and
false, errors as #N/A. The empty query matches every cell with a value (or
formula). At most --limit matches (default 10000; 0 is no limit); a cut
search has truncated.after, the last cell matched."##
            .replace("{REASONS}", &reasons()),
        ..Default::default()
    }
}

/// reasons lists the reasons of not_replaceable, a line each.
fn reasons() -> String {
    let line = |(reason, doc): &(&str, &str)| format!("  {reason:<12}  {doc}\n");
    xlsx_read::NOT_REPLACEABLE.iter().map(line).collect()
}

/// runFind is the find handler (chunk 7): --sheet checked by sheetFlag (usage
/// unless sheet:Name or Name); the input read once; --limit as
/// parseLimit; read.Find with --view values (default) or formulas; the
/// result printed as runRead prints.
pub(crate) fn run_find(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let limit = parse_limit(p)?;
    let sheet = sheet_flag(p)?;
    let input = Rc::new(read_input(p)?);
    let req = xlsx_read::FindRequest {
        query: p.args[1].clone(),
        ignore_case: p.has("ignore-case"),
        sheet: sheet_address(&sheet),
        view: view_flag(p, xlsx_model::VIEW_VALUES),
        limit,
    };
    print(
        p,
        stdout,
        &xlsx_read::find(&input, &req, &Default::default())?,
    )
}
