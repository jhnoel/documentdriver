package xlsxcli

import (
	"io"
	"os"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// kinds are the --kind values of the draft contract; A1 implements only
// workbook and refuses the others as not yet supported (A2).
var kinds = []string{"workbook", "names", "tables", "styles", "comments"}

// readCommand is the grammar and help of xlsx read.
func readCommand() *cli.Command {
	return &cli.Command{
		Name:    "read",
		Args:    []string{"file.xlsx"},
		Place:   &cli.Place{Name: "sheet|range", Flags: []string{"sheet", "range"}, Flag: placeFlag},
		JSON:    true,
		Summary: "show the workbook, or the cells of a sheet or range",
		Flags: []cli.Flag{
			{Name: "sheet", Value: "sheet:Name", Help: "read a sheet's used range (Budget or sheet:Budget)"},
			{Name: "range", Value: "address", Help: "read a range: Budget!A1:D10, Budget!5:7, Budget!C:E, name:X, table:T, table:T/column:C"},
			{Name: "view", Value: "view", Enum: model.Views, Help: "cells (default): values and formulas; values: stored values only; formulas: formulas only"},
			{Name: "group", Help: "with --view formulas: list each shared formula filling a rectangle once, in groups (cells are then not in row order)"},
			{Name: "limit", Value: "n", Help: "at most n cells, cut at a whole row (default 10000; 0 is no limit)"},
			{Name: "kind", Value: "kind", Enum: kinds, Help: "what to list (default workbook; comments: every cell comment, with --sheet one sheet's; names, tables and styles are not yet supported)"},
			{Name: "detail", Value: "detail", Enum: []string{"styles"}, Help: "with --sheet or --range: add styles, the stored cells' formats in range.format's fields"},
		},
		Help: `Prints JSON. With neither --sheet nor --range: the workbook summary,
sheets (id, name, state, stored dimension, tables), defined names, tables
and notes. With --sheet Budget (its used range) or --range: the
cells, keyed by address ("B2": 1200), with the range read, the sheet's
used range, merges, and hidden rows and columns ("Budget!5:7",
"Budget!C:C"). A row of height zero is not hidden; only rows and columns
marked hidden are listed.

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

At most --limit cells (default 10000; 0 is no limit), cut at a whole
row: a cut read has truncated.next, the range to read next. values_stale
says the workbook asks Excel to recalculate when it opens, so stored
values may be out of date; read never calculates. --detail styles adds
styles: rectangles of stored cells that share a format, each
{"at":"Budget!A1:D1","bold":true,"fill":"DDEBF7"} in range.format's
fields, so sending one back as range.format changes nothing. Default
fields are left out; a format these fields cannot show (a theme colour,
a pattern fill, edges that differ, a row's or column's own format) is
left out with a note. ` + "`" + cli.Spell("xlsx", "help values") + "`" + ` lists
the value forms. Every result starts with base, the file's hash, and has
notes: what could not be read or shown. Read never writes.`,
	}
}

// runRead is the read handler (chunk 7).
//
//   - The input is read once (os.ReadFile; an error is cli.CodeIO), and
//     passed to internal/xlsx/read.
//   - --limit: absent is read.DefaultLimit; a decimal integer >= 0
//     (0 is no limit); anything else is usage, path --limit.
//   - --kind is checked first. Other than workbook: invalid_operation
//     "not yet supported" (path --kind), listing the kinds A1 has
//     (workbook), whatever else is given. --kind workbook with --sheet or
//     --range: usage, path --kind.
//   - --detail styles without --sheet or --range: usage, path --detail.
//   - --group without --view formulas: usage, path --group. --view or
//     --limit without --sheet or --range: usage, path --view or --limit
//     ("goes with --sheet or --range").
//   - --sheet other than sheet:Name or Name, or --range outside the address
//     grammar: usage at the flag (sheetFlag, rangeFlag).
//   - Neither --sheet nor --range: read.Workbook. Otherwise read.Cells
//     with model.ParseView of --view (default cells).
//   - The result is encoded with cli.Marshal and printed with
//     cli.WriteJSON (honouring --pretty); a write error is cli.CodeIO.
func runRead(p *cli.Parsed, stdout io.Writer) error {
	// --kind is checked first: a kind other than workbook is
	// invalid_operation whatever else is given.
	if p.Has("kind") && p.Get("kind") == "comments" {
		return runReadComments(p, stdout)
	}
	if p.Has("kind") && p.Get("kind") != "workbook" {
		return cli.Errorf(cli.CodeInvalidOperation, "--kind", "not yet supported: --kind %s (workbook and comments are)", p.Get("kind")).WithHint("without --kind, read lists the workbook's sheets, names and tables")
	}
	if p.Has("kind") && (p.Has("sheet") || p.Has("range")) {
		return cli.Errorf(cli.CodeUsage, "--kind", "--kind workbook goes with neither --sheet nor --range")
	}
	if p.Has("group") && !(p.Has("view") && p.Get("view") == "formulas") {
		return cli.Errorf(cli.CodeUsage, "--group", "--group goes with --view formulas")
	}
	if !p.Has("sheet") && !p.Has("range") {
		if p.Has("view") {
			return sheetsHint(p, cli.Errorf(cli.CodeUsage, "--view", "--view goes with --sheet or --range"))
		}
		if p.Has("limit") {
			return sheetsHint(p, cli.Errorf(cli.CodeUsage, "--limit", "--limit goes with --sheet or --range"))
		}
		if p.Has("detail") {
			return sheetsHint(p, cli.Errorf(cli.CodeUsage, "--detail", "--detail goes with --sheet or --range"))
		}
	}
	limit, err := parseLimit(p)
	if err != nil {
		return err
	}
	sheet, err := sheetFlag(p)
	if err != nil {
		return err
	}
	if err := rangeFlag(p); err != nil {
		return err
	}
	input, err := os.ReadFile(p.Args[0]) //nolint:gosec // G304: the workbook is the file the caller named
	if err != nil {
		return cli.Errorf(cli.CodeIO, "", "read the workbook: %v", err)
	}
	if !p.Has("sheet") && !p.Has("range") {
		res, err := read.Workbook(input, read.Options{})
		if err != nil {
			return err
		}
		b, err := cli.Marshal(res)
		if err != nil {
			return err
		}
		return p.WriteResult(stdout, b)
	}
	view := model.ViewCells
	if p.Has("view") {
		view, _ = model.ParseView(p.Get("view"))
	}
	res, err := read.Cells(input, read.CellsRequest{
		Range:  p.Get("range"),
		Sheet:  sheetAddress(sheet),
		View:   view,
		Limit:  limit,
		Group:  p.Has("group"),
		Styles: p.Has("detail"),
	}, read.Options{})
	if err != nil {
		return err
	}
	b, err := cli.Marshal(res)
	if err != nil {
		return err
	}
	return p.WriteResult(stdout, b)
}

// runReadComments is --kind comments: read.Comments, narrowed to the
// sheet --sheet names (sheetFlag).
// --range, --view, --group, --limit and --detail are usage errors at
// their flag ("does not go with --kind comments").
func runReadComments(p *cli.Parsed, stdout io.Writer) error {
	for _, f := range []string{"range", "view", "group", "limit", "detail"} {
		if p.Has(f) {
			return cli.Errorf(cli.CodeUsage, "--"+f, "--%s does not go with --kind comments", f)
		}
	}
	name, err := sheetFlag(p)
	if err != nil {
		return err
	}
	input, err := os.ReadFile(p.Args[0]) //nolint:gosec // G304: the workbook is the file the caller named
	if err != nil {
		return cli.Errorf(cli.CodeIO, "", "read the workbook: %v", err)
	}
	res, err := read.Comments(input, name, read.Options{})
	if err != nil {
		return err
	}
	b, err := cli.Marshal(res)
	if err != nil {
		return err
	}
	return p.WriteResult(stdout, b)
}

// parseLimit reads --limit: read.DefaultLimit when absent; a usage error
// (path --limit) unless it is a decimal integer from 0 to 1<<31-1 without
// sign or spaces.
func parseLimit(p *cli.Parsed) (int, error) {
	if !p.Has("limit") {
		return read.DefaultLimit, nil
	}
	s := p.Get("limit")
	const maxLimit = 1<<31 - 1
	if s == "" {
		return 0, cli.Errorf(cli.CodeUsage, "--limit", "--limit must be a decimal integer from 0 to %d", maxLimit)
	}
	n := 0
	for i := 0; i < len(s); i++ {
		c := s[i]
		if c < '0' || c > '9' {
			return 0, cli.Errorf(cli.CodeUsage, "--limit", "--limit must be a decimal integer from 0 to %d", maxLimit)
		}
		d := int(c - '0')
		if n > (maxLimit-d)/10 {
			return 0, cli.Errorf(cli.CodeUsage, "--limit", "--limit must be a decimal integer from 0 to %d", maxLimit)
		}
		n = n*10 + d
	}
	return n, nil
}
