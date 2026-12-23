use crate::*;
use gostd::Result;
use gostd::errors::path_error;
use std::io::{Read, Write};
use std::rc::Rc;

/// kinds are the --kind values of the draft contract; A1 implements only
/// workbook and refuses the others as not yet supported (A2).
pub(crate) const KINDS: &[&str] = &["workbook", "names", "tables", "styles", "comments"];

/// readCommand is the grammar and help of xlsx read.
pub(crate) fn read_command() -> cli::Command {
    cli::Command {
        name: "read".into(),
        args: strings(&["file.xlsx"]),
        place: Some(cli::Place {
            name: "sheet|range",
            flags: &["sheet", "range"],
            flag: place_flag,
        }),
        json: true,
        summary: "show the workbook, or the cells of a sheet or range".into(),
        flags: vec![
            flag(
                "sheet",
                "sheet:Name",
                &[],
                "read a sheet's used range (Budget or sheet:Budget)",
            ),
            flag(
                "range",
                "address",
                &[],
                "read a range: Budget!A1:D10, Budget!5:7, Budget!C:E, name:X, table:T, table:T/column:C",
            ),
            flag(
                "view",
                "view",
                xlsx_model::VIEWS,
                "cells (default): values and formulas; values: stored values only; formulas: formulas only",
            ),
            flag(
                "group",
                "",
                &[],
                "with --view formulas: list each shared formula filling a rectangle once, in groups (cells are then not in row order)",
            ),
            flag(
                "limit",
                "n",
                &[],
                "at most n cells, cut at a whole row (default 10000; 0 is no limit)",
            ),
            flag(
                "kind",
                "kind",
                KINDS,
                "what to list (default workbook; comments: every cell comment, with --sheet one sheet's; names, tables and styles are not yet supported)",
            ),
            flag(
                "detail",
                "detail",
                &["styles"],
                "with --sheet or --range: add styles, the stored cells' formats in range.format's fields, and columns and rows, the widths and heights set by hand",
            ),
        ],
        help: [
            r##"Prints JSON. With neither --sheet nor --range: the workbook summary,
sheets (id, name, state, stored dimension, freeze, tables), names (name,
scope, refers_to, hidden), tables (name, sheet, ref, columns), properties,
hazards and notes. freeze is the first cell that scrolls, left out when
nothing is frozen; comments is how many a sheet has, left out when none.
With --sheet Budget (its used range) or --range: the
cells, keyed by address ("B2": 1200), with the range read, the sheet's
used range, merges, and hidden rows and columns ("Budget!5:7",
"Budget!C:C"). A row of height zero is not hidden; only rows and columns
marked hidden are listed. hyperlinks, validations and
conditional_formats are those that meet the range, whole, each with at and
the fields of the operation that sets it; auto_filter is the sheet's
filter when it meets the range; comments are those on its cells, as
--kind comments shows them. A chartsheet, dialog or macro sheet has no
cells, and a note.

--view cells (the default) shows a formula cell as {"f":"=B2+C2","v":2400}:
v is the value the file stored, left out when it stored none. --view
values shows the stored values only, --view formulas the formulas only.
With --view formulas, --group lists each shared formula that fills a
rectangle once, in groups ({"at":"Budget!D2:D100","f":"=B2+C2"}, f
written for the top-left cell), and leaves its cells out; the other
shared-formula cells then come after the rest, so under --group cells
are not in row-major order.
Formulas are shown as Excel shows them (A1#, @, Table[@Col], no _xlfn.);
a cell that shares a formula shows its own formula written out. A cell
filled by a dynamic-array formula is {"v":3,"spill":"Budget!A1"}, naming
the formula's cell; the cells of a legacy array formula (entered with
Ctrl+Shift+Enter), its own cell included, also have "array":"cse", and
those of a data table "array":"data_table".

--kind comments prints {"comments"}: at, author and text of each, with
threaded and replies for a threaded comment.

At most --limit cells (default 10000; 0 is no limit), cut at a whole
row, and at most 64 MiB: a cut read has truncated.next, the range to read
next, and a note. A first row longer than the limit is read whole; one
past 64 MiB is operation_failed. merges are shown whole, hidden only
within the range. hazards has
stale_values when the workbook asks Excel to recalculate when it opens, so
stored values may be out of date; read never calculates. --detail styles adds
styles: rectangles of stored cells that share a format, each
{"at":"Budget!A1:D1","bold":true,"fill":"#DDEBF7"} in range.format's
fields, so sending one back as range.format changes nothing. Default
fields are left out; a format these fields cannot show (a theme colour,
a pattern fill, edges that differ, a row's or column's own format) is
left out with a note. columns ({"at":"Budget!C:E","width":20}, in
characters) and rows ({"at":"Budget!5:7","height":30}, in points) are the
widths and heights set by hand, in column.format's and row.format's
fields; one Excel sizes by itself is not listed. "##,
            "`",
            &cli::spell("xlsx", "help values"),
            "`",
            r##" lists
the value forms. Every result starts with base, the file's hash, and has
notes ({"at","reason"}, at most 1,000): what could not be read or shown. Read never writes."##,
        ]
        .concat(),
        ..Default::default()
    }
}

/// usage is a usage error at flag, with message msg.
fn usage(flag: &str, msg: String) -> gostd::Error {
    cli::Error::new(cli::CODE_USAGE, &format!("--{flag}"), msg).into()
}

/// read_input reads the file the caller named; a failure is cli.CodeIO.
pub(crate) fn read_input(p: &cli::Parsed) -> Result<Vec<u8>> {
    let path = &p.args[0];
    let read = || {
        let mut f =
            std::fs::File::open(gostd::os::path(path)).map_err(|e| path_error("open", path, e))?;
        let mut b = Vec::new();
        f.read_to_end(&mut b)
            .map_err(|e| path_error("read", path, e))?;
        Ok(b)
    };
    read()
        .map_err(|err: gostd::Error| cli::err!(cli::CODE_IO, "", "read the workbook: {err}").into())
}

/// view_flag is --view, or default when it is absent.
pub(crate) fn view_flag(p: &cli::Parsed, default: xlsx_model::View) -> xlsx_model::View {
    if !p.has("view") {
        return default;
    }
    xlsx_model::parse_view(p.get("view")).unwrap_or_default()
}

/// runRead is the read handler (chunk 7).
///
///   - The input is read once (os.ReadFile; an error is cli.CodeIO), and
///     passed to internal/xlsx/read.
///   - --limit: absent is read.DefaultLimit; a decimal integer >= 0
///     (0 is no limit); anything else is usage, path --limit.
///   - --kind is checked first. Other than workbook: invalid_operation
///     "not yet supported" (path --kind), listing the kinds A1 has
///     (workbook), whatever else is given. --kind workbook with --sheet or
///     --range: usage, path --kind.
///   - --detail styles without --sheet or --range: usage, path --detail.
///   - --group without --view formulas: usage, path --group. --view or
///     --limit without --sheet or --range: usage, path --view or --limit
///     ("goes with --sheet or --range").
///   - --sheet other than sheet:Name or Name, or --range outside the address
///     grammar: usage at the flag (sheetFlag, rangeFlag).
///   - Neither --sheet nor --range: read.Workbook. Otherwise read.Cells
///     with model.ParseView of --view (default cells).
///   - The result is encoded with cli.Marshal and printed with
///     cli.WriteJSON (honouring --pretty); a write error is cli.CodeIO.
pub(crate) fn run_read(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    // --kind is checked first: a kind other than workbook is
    // invalid_operation whatever else is given.
    if p.has("kind") && p.get("kind") == "comments" {
        return run_read_comments(p, stdout);
    }
    if p.has("kind") && p.get("kind") != "workbook" {
        let msg = format!(
            "not yet supported: --kind {} (workbook and comments are)",
            p.get("kind")
        );
        return Err(cli::Error::new(cli::CODE_INVALID_OPERATION, "--kind", msg)
            .with_hint("without --kind, read lists the workbook's sheets, names and tables")
            .into());
    }
    let cells = p.has("sheet") || p.has("range");
    if p.has("kind") && cells {
        return Err(usage(
            "kind",
            "--kind workbook goes with neither --sheet nor --range".into(),
        ));
    }
    if p.has("group") && p.get("view") != "formulas" {
        return Err(usage("group", "--group goes with --view formulas".into()));
    }
    if !cells {
        for f in ["view", "limit", "detail"] {
            if p.has(f) {
                let e = cli::err!(
                    cli::CODE_USAGE,
                    format!("--{f}"),
                    "--{f} goes with --sheet or --range"
                );
                let hint = "add --sheet sheet:Budget for a whole sheet, or --range Budget!A1:D10; read without flags lists the sheets";
                return Err(e.with_hint(hint).into());
            }
        }
    }
    let limit = parse_limit(p)?;
    let sheet = sheet_flag(p)?;
    range_flag(p)?;
    let input = Rc::new(read_input(p)?);
    if !cells {
        return print(
            p,
            stdout,
            &xlsx_read::workbook(&input, &Default::default())?,
        );
    }
    let req = xlsx_read::CellsRequest {
        range: p.get("range").to_string(),
        sheet: sheet_address(&sheet),
        view: view_flag(p, xlsx_model::VIEW_CELLS),
        limit,
        group: p.has("group"),
        styles: p.has("detail"),
        ..Default::default()
    };
    print(
        p,
        stdout,
        &xlsx_read::cells(&input, &req, &Default::default())?,
    )
}

/// runReadComments is --kind comments: read.Comments, narrowed to the
/// sheet --sheet names (sheet_flag).
/// --range, --view, --group, --limit and --detail are usage errors at
/// their flag ("does not go with --kind comments").
pub(crate) fn run_read_comments(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    for f in ["range", "view", "group", "limit", "detail"] {
        if p.has(f) {
            return Err(usage(f, format!("--{f} does not go with --kind comments")));
        }
    }
    let name = sheet_flag(p)?;
    let input = Rc::new(read_input(p)?);
    print(
        p,
        stdout,
        &xlsx_read::comments(&input, &name, &Default::default())?,
    )
}

/// parseLimit reads --limit: read.DefaultLimit when absent; a usage error
/// (path --limit) unless it is a decimal integer from 0 to 1<<31-1 without
/// sign or spaces.
pub(crate) fn parse_limit(p: &cli::Parsed) -> Result<i64> {
    if !p.has("limit") {
        return Ok(xlsx_read::DEFAULT_LIMIT);
    }
    let s = p.get("limit");
    let max = i64::from(i32::MAX);
    let digits = s.bytes().all(|c| c.is_ascii_digit());
    match s.parse::<i64>() {
        Ok(n) if digits && n <= max => Ok(n),
        _ => Err(usage(
            "limit",
            format!("--limit must be a decimal integer from 0 to {max}"),
        )),
    }
}
