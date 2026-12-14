package apply

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// stylesBook has a cell that spells its default style out (s="0"), as
// POI writes it, and plain cells around it.
func stylesBook() xlsxtest.Book {
	return xlsxtest.Book{
		Sheets: []xlsxtest.Sheet{{Name: "Budget", Dimension: "A1:D3",
			Rows: `<row r="1"><c r="A1" s="0"><v>1</v></c><c r="B1"><v>2</v></c><c r="C1"><v>3</v></c><c r="D1"><v>4</v></c></row>` +
				`<row r="2"><c r="A2"><v>5</v></c><c r="B2"><v>6</v></c></row>` +
				`<row r="3"><c r="A3"><v>7</v></c></row>`}},
	}
}

// TestE2EStylesReadBack is the read --detail styles contract on the
// real path: formats a plan writes read back as regions in its fields,
// and sending the regions back as range.format writes nothing.
func TestE2EStylesReadBack(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, err := stylesBook().Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		// A default spelled out is the default: formatting it so
		// leaves its bytes alone.
		identity(t, in, ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Budget!A1:B1"), Valign: ops.Ptr("bottom"), Bold: ops.Ptr(false), Border: ops.Ptr("none")}))

		out := filepath.Join(t.TempDir(), "out.xlsx")
		if _, err := Run(in, ops.NewPlan(
			&ops.RangeFormat{At: ops.AtRange("Budget!A1:B2"), Bold: ops.Ptr(true), Fill: ops.Ptr("ddebf7")},
			&ops.RangeFormat{At: ops.AtRange("Budget!C1"), Border: ops.Ptr("thin"), BorderColor: ops.Ptr("FF0000")},
			&ops.RangeFormat{At: ops.AtRange("Budget!D1"), NumberFormat: ops.Ptr("0.00"), Align: ops.Ptr("right")},
		), Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		data, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		res, err := read.Cells(data, read.CellsRequest{Sheet: "sheet:Budget", Styles: true}, read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		got, err := cli.Marshal(res.Styles)
		if err != nil {
			t.Fatal(err)
		}
		want := `[{"at":"Budget!A1:B2","bold":true,"fill":"DDEBF7"},` +
			`{"at":"Budget!C1","border":"thin","border_color":"FF0000"},` +
			`{"at":"Budget!D1","number_format":"0.00","align":"right"}]`
		if string(got) != want {
			t.Fatalf("styles = %s\nwant %s", got, want)
		}
		if len(res.Notes) != 0 {
			t.Errorf("notes %v", res.Notes)
		}
		var back []ops.Spec
		for _, r := range *res.Styles {
			f := r.Format
			back = append(back, &ops.RangeFormat{At: ops.AtRange(r.At), NumberFormat: f.NumberFormat, Bold: f.Bold, Italic: f.Italic, Underline: f.Underline,
				Color: f.Color, Fill: f.Fill, Align: f.Align, Valign: f.Valign, Wrap: f.Wrap, Border: f.Border, BorderColor: f.BorderColor})
		}
		identity(t, out, ops.NewPlan(back...))
	})
}

// identity applies plan to the workbook at path and fails unless it
// saved nothing, reported no part and no change, and left the file as
// it was.
func identity(t *testing.T, path string, plan *ops.Plan) {
	t.Helper()
	before, err := os.ReadFile(path) //nolint:gosec // test input
	if err != nil {
		t.Fatal(err)
	}
	res, err := Run(path, plan, Options{})
	if err != nil {
		t.Fatal(err)
	}
	if res.Saved != "" || len(res.Parts) != 0 || len(res.Changed) != 0 {
		t.Errorf("not a no-op: saved %q parts %v changed %s", res.Saved, res.Parts, res.Changed)
	}
	if after, err := os.ReadFile(path); err != nil || string(after) != string(before) { //nolint:gosec // test input
		t.Error("the workbook changed")
	}
}

// fmtBook has a col run over A:E with a width and a style (xf 1, number
// format 0.00), a cell in it with that style, and row 3 with a style,
// a height and a cell of its own, and row 5 with a height and hidden
// spelled out (customFormat, customHeight spelled "true", as
// some generators write it), and row 6 with a height Excel computed
// (no customHeight).
func fmtBook() xlsxtest.Book {
	return xlsxtest.Book{
		XFs: []int{0, 2},
		Sheets: []xlsxtest.Sheet{{Name: "Fmt", Dimension: "A1:A6",
			Head: `<cols><col min="1" max="5" width="12.5" customWidth="1" style="1"/></cols>`,
			Rows: `<row r="1"><c r="A1" s="1"><v>1</v></c></row>` +
				`<row r="3" s="1" customFormat="true" ht="20" customHeight="1"><c r="A3" s="1"><v>2</v></c></row>` +
				`<row r="5" ht="15.750" customHeight="true" hidden="0"><c r="A5" s="1"><v>4</v></c></row>` +
				`<row r="6" ht="15"><c r="A6" s="1"><v>5</v></c></row>`}},
	}
}

// TestE2EWholeFormatIdentity: whole-column and whole-row formats, and
// column.format and row.format, whose fields the columns and rows
// already have write nothing: no empty col, no split run, no row style
// (docs/contract.md §9, a no-op save writes nothing).
func TestE2EWholeFormatIdentity(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, c := range []struct {
			name string
			plan *ops.Plan
		}{
			{"range.format one column inside a run", ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Fmt!B:B"), NumberFormat: ops.Ptr("0.00")})},
			{"range.format the run's columns", ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Fmt!A:E"), NumberFormat: ops.Ptr("0.00"), Italic: ops.Ptr(false)})},
			{"range.format a column past the run", ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Fmt!F:G"), Italic: ops.Ptr(false)})},
			{"range.format across the run's end", ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Fmt!D:H"), Bold: ops.Ptr(false)})},
			{"range.format a styled row", ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Fmt!3:3"), NumberFormat: ops.Ptr("0.00")})},
			{"range.format a row under styled columns", ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Fmt!2:2"), Italic: ops.Ptr(false)})},
			{"column.format width inside a run", ops.NewPlan(&ops.ColumnFormat{At: ops.AtCols("Fmt!B:C"), Width: ops.Ptr(12.5)})},
			{"column.format shown inside a run", ops.NewPlan(&ops.ColumnFormat{At: ops.AtCols("Fmt!B:B"), Hidden: ops.Ptr(false)})},
			{"column.format shown past the run", ops.NewPlan(&ops.ColumnFormat{At: ops.AtCols("Fmt!F:F"), Hidden: ops.Ptr(false)})},
			{"row.format same height", ops.NewPlan(&ops.RowFormat{At: ops.AtRows("Fmt!3:3"), Height: ops.Ptr(20.0), Hidden: ops.Ptr(false)})},
			{"row.format height and shown as spelled", ops.NewPlan(&ops.RowFormat{At: ops.AtRows("Fmt!5:5"), Height: ops.Ptr(15.75), Hidden: ops.Ptr(false)})},
			{"row.format shown rows", ops.NewPlan(&ops.RowFormat{At: ops.AtRows("Fmt!1:4"), Hidden: ops.Ptr(false)})},
		} {
			t.Run(c.name, func(t *testing.T) {
				in, err := fmtBook().Write(t.TempDir(), "in.xlsx")
				if err != nil {
					t.Fatal(err)
				}
				identity(t, in, c.plan)
			})
		}
	})
}

// TestE2EWholeFormatNotHeld: values a column or row does not have are
// still written: a row without a format of its own under a styled
// column lacks a field that column's style lacks (the row gets a style),
// a column format that differs splits the run, and a height Excel
// computed is made custom.
func TestE2EWholeFormatNotHeld(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, c := range []struct {
			name string
			plan *ops.Plan
		}{
			{"row under a 0.00 column made General", ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Fmt!2:2"), NumberFormat: ops.Ptr("General")})},
			{"column inside the run made General", ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Fmt!C:C"), NumberFormat: ops.Ptr("General")})},
			{"computed height made custom", ops.NewPlan(&ops.RowFormat{At: ops.AtRows("Fmt!6:6"), Height: ops.Ptr(15.0)})},
			{"column inside the run wider", ops.NewPlan(&ops.ColumnFormat{At: ops.AtCols("Fmt!C:C"), Width: ops.Ptr(30.0)})},
		} {
			t.Run(c.name, func(t *testing.T) {
				in, err := fmtBook().Write(t.TempDir(), "in.xlsx")
				if err != nil {
					t.Fatal(err)
				}
				res, err := Run(in, c.plan, Options{Out: filepath.Join(t.TempDir(), "out.xlsx")})
				if err != nil {
					t.Fatal(err)
				}
				if res.Saved == "" || len(res.Parts) == 0 {
					t.Errorf("a change wrote nothing: %+v", res)
				}
			})
		}
	})
}
