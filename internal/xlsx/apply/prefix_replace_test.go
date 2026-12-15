package apply

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// prefixBook is a workbook whose one sheet writes SpreadsheetML with the
// x: prefix (as ClosedXML does), holding a number in A1 and an inline
// string in A2 and a rich inline string in A3.
func prefixBook() xlsxtest.Book {
	return xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "P", Prefix: "x", Dimension: "A1:A3",
		Rows: `<x:row r="1"><x:c r="A1"><x:v>1</x:v></x:c></x:row>` +
			`<x:row r="2"><x:c r="A2" t="inlineStr"><x:is><x:t>Merged a</x:t></x:is></x:c></x:row>` +
			`<x:row r="3"><x:c r="A3" t="inlineStr"><x:is><x:r><x:t>Merged</x:t></x:r><x:r><x:t> b</x:t></x:r></x:is></x:c></x:row>`}}}
}

// TestTextReplacePrefixedInline: text.replace on an inline-string cell
// of a sheet whose main namespace is prefixed (x:) applies: on an input
// inline string, on a cell cell.set or range.set wrote earlier in the
// plan, and twice on the same cell; read shows the replaced text
// (hunt 8 X1: these failed internal, "undeclared namespace prefix x").
func TestTextReplacePrefixedInline(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, err := prefixBook().Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		repl := func(at, sel, with string) *ops.TextReplace {
			return &ops.TextReplace{At: ops.AtText(at), Select: sel, With: with}
		}
		for _, tc := range []struct {
			name string
			plan *ops.Plan
			at   string
			want string
		}{
			{"input inline", ops.NewPlan(repl("P!A2", "Merged", "Z")), "A2", `"Z a"`},
			{"cell.set then replace", ops.NewPlan(
				&ops.CellSet{At: ops.AtCell("P!B2"), Value: ops.Str("Merged x")},
				repl("P!B2", "Merged", "Z")), "B2", `"Z x"`},
			{"range.set then replace", ops.NewPlan(
				&ops.RangeSet{At: ops.AtRange("P!C1:C2"), Values: ops.Grid{{ops.Str("Merged y")}, {ops.Num(2)}}},
				repl("P!C1", "Merged", "Z")), "C1", `"Z y"`},
			{"replace twice", ops.NewPlan(
				repl("P!A2", "Merged", "Z"),
				repl("P!A2", "Z", "Y")), "A2", `"Y a"`},
			// Replaced and back: the plan applies and, as a no-op save,
			// writes nothing.
			{"replace then back", ops.NewPlan(
				repl("P!A2", "Merged", "Z"),
				repl("P!A2", "Z", "Merged")), "", ""},
		} {
			t.Run(tc.name, func(t *testing.T) {
				out := filepath.Join(t.TempDir(), "out.xlsx")
				res, err := Run(in, tc.plan, Options{Out: out})
				if err != nil {
					t.Fatal(err)
				}
				if tc.at == "" {
					if len(res.Parts) != 0 {
						t.Errorf("parts %v, want none", res.Parts)
					}
					return
				}
				data, err := os.ReadFile(out) //nolint:gosec // test output
				if err != nil {
					t.Fatal(err)
				}
				c, err := read.Cells(data, read.CellsRequest{Sheet: model.SheetID("P")}, read.Options{})
				if err != nil {
					t.Fatal(err)
				}
				b, err := cli.Marshal(c.Cells)
				if err != nil {
					t.Fatal(err)
				}
				if want := `"` + tc.at + `":` + tc.want; !strings.Contains(string(b), want) {
					t.Errorf("read shows %s, want %s", b, want)
				}
			})
		}
	})
}

// TestTextReplacePrefixedRich: text.replace on a rich inline string of a
// prefixed sheet is refused as rich text (operation_failed at "at"), as
// in an unprefixed sheet, not failed internal.
func TestTextReplacePrefixedRich(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, err := prefixBook().Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		_, err = Run(in, ops.NewPlan(&ops.TextReplace{At: ops.AtText("P!A3"), Select: "Merged", With: "Z"}), Options{})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeOperationFailed || !strings.Contains(e.Message, "rich text") {
			t.Fatalf("got %v, want operation_failed: cannot replace rich text", err)
		}
	})
}
