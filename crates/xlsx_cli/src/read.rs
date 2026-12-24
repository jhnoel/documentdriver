use crate::*;
use gostd::Result;
use gostd::errors::path_error;
use std::io::{Read, Write};
use std::rc::Rc;

/// The keys of what read prints.
const READ_RESULTS: &[cli::ResultForm] = &[
    cli::ResultForm {
        of: "without --sheet or --range",
        shared: &[cli::BASE, cli::NOTES],
        keys: &[
            cli::key(
                "hazards",
                "what is wrong with it, each {\"kind\", \"at\", \"detail\"}",
            ),
            cli::key(
                "sheets",
                "the sheets in order, each {\"id\", \"name\", \"state\", \"dimension\", \"freeze\", \"tables\"}",
            ),
            cli::key(
                "names",
                "the defined names, each {\"name\", \"scope\", \"refers_to\"}",
            ),
            cli::key(
                "tables",
                "the tables, each {\"name\", \"sheet\", \"ref\", \"columns\"}",
            ),
            cli::key(
                "properties",
                "title, author and the other document properties",
            ),
        ],
    },
    cli::ResultForm {
        of: "with --sheet or --range",
        shared: &[cli::BASE, cli::NOTES],
        keys: &[
            cli::key(
                "hazards",
                "what is wrong with it, each {\"kind\", \"at\", \"detail\"}",
            ),
            cli::key("sheet", "the sheet"),
            cli::maybe("range", "the range read"),
            cli::maybe("used_range", "with --sheet: the range that holds cells"),
            cli::key("view", "cells, values or formulas"),
            cli::key("cells", "the cells by address, {\"B2\": 1200}"),
            cli::maybe(
                "groups",
                "with --group: the shared formulas, each {\"at\", \"f\"}",
            ),
            cli::key("merges", "the merged ranges"),
            cli::key("hyperlinks", "the links, as range.set_hyperlink takes them"),
            cli::key(
                "validations",
                "the data validations, as range.set_validation takes them",
            ),
            cli::key(
                "conditional_formats",
                "the conditional formats, as range.set_conditional_format takes them",
            ),
            cli::maybe("auto_filter", "the filter of the sheet, when it has one"),
            cli::key("comments", "the comments, as with --kind comments"),
            cli::key("hidden", "the hidden rows and columns"),
            cli::maybe(
                "columns",
                "with --detail styles: the columns whose width is set by hand",
            ),
            cli::maybe(
                "rows",
                "with --detail styles: the rows whose height is set by hand",
            ),
            cli::maybe(
                "styles",
                "with --detail styles: the formats, as range.format takes them",
            ),
            cli::maybe(
                "truncated",
                "when --limit cut the output: {\"next\"}, the range to read next",
            ),
        ],
    },
    cli::ResultForm {
        of: "with another --kind, which has its own of these",
        shared: &[cli::BASE, cli::NOTES],
        keys: &[
            cli::maybe("names", "the defined names, as without --kind"),
            cli::maybe("tables", "the tables, as without --kind"),
            cli::maybe("styles", "the formats in use"),
            cli::maybe(
                "columns",
                "with --kind styles: the columns whose width is set by hand",
            ),
            cli::maybe(
                "rows",
                "with --kind styles: the rows whose height is set by hand",
            ),
            cli::maybe(
                "comments",
                "the comments, each with its cell, author and text",
            ),
            cli::maybe("truncated", "when --limit cut the output"),
        ],
    },
];

/// kinds are the --kind values.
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
        results: READ_RESULTS,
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
            cli::limit_flag("cells, cut at a whole row"),
            cli::Flag {
                hint: "without --kind, read lists the workbook's sheets, names and tables; --kind styles shows the formats of cells".into(),
                ..flag(
                    "kind",
                    "kind",
                    KINDS,
                    "what to list: workbook (default), with its names and tables, or names, tables, styles or comments alone, with --sheet one sheet's",
                )
            },
            flag(
                "detail",
                "detail",
                &["styles"],
                "with --sheet or --range: add styles, the stored cells' formats in range.format's fields, and columns and rows, the widths and heights set by hand",
            ),
        ],
        help: [
            r##"Prints JSON. With neither --sheet nor --range: the workbook summary,
sheets (id, name, state, stored dimension, freeze, tables), names (id, name,
scope, refers_to, hidden), tables (id, at, name, header, style, columns), properties,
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

--kind names and --kind tables print {"names"} and {"tables"} alone, as the
summary has them; with --sheet, the names scoped to the sheet. A table's
entry, with op, is the table.add that makes it.
--kind styles prints {"styles","columns","rows"}, what --detail styles
adds, for every worksheet; a sheet that cannot be read is left out with a
note.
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
///   - --kind workbook with --sheet or --range: usage, path --kind.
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
    if p.has("kind") && p.get("kind") != "workbook" {
        return run_read_kind(p, stdout);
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
                let message = format!("--{f} goes with --sheet or --range");
                let err = cli::Error::new(cli::CODE_USAGE, &format!("--{f}"), message);
                return Err(sheets_hint(p, err));
            }
        }
    }
    let limit = p.limit()?;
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
        &xlsx_read::cells(&input, &req, &Default::default())
            .map_err(|err| with_there_at_flag(p, err))?,
    )
}

/// run_read_kind is --kind names, tables, styles and comments: one list of
/// the workbook, narrowed to the sheet --sheet names (sheet_flag). Another
/// flag that says what to read of a sheet is a usage error; --limit goes with
/// styles, whose cells it counts.
pub(crate) fn run_read_kind(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let kind = p.get("kind");
    for f in ["range", "view", "group", "limit", "detail"] {
        if p.has(f) && (f, kind) != ("limit", "styles") {
            return Err(usage(f, format!("--{f} does not go with --kind {kind}")));
        }
    }
    let limit = p.limit()?;
    let sheet = sheet_flag(p)?;
    let input = Rc::new(read_input(p)?);
    let opt = Default::default();
    let there = |err| with_there_at_flag(p, err);
    match kind {
        "names" => print(
            p,
            stdout,
            &xlsx_read::names(&input, &sheet, &opt).map_err(there)?,
        ),
        "tables" => print(
            p,
            stdout,
            &xlsx_read::tables(&input, &sheet, &opt).map_err(there)?,
        ),
        "styles" => print(
            p,
            stdout,
            &xlsx_read::styles(&input, &sheet, limit, &opt).map_err(there)?,
        ),
        _ => print(
            p,
            stdout,
            &xlsx_read::comments(&input, &sheet, &opt).map_err(there)?,
        ),
    }
}
