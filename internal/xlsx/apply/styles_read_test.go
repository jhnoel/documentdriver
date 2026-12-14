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
