package apply

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// brokenStylesBook is a workbook whose styles part is body (written as
// xl/styles.xml with its relationship), with cell A3 of style 1.
func brokenStylesBook(body string) xlsxtest.Book {
	return xlsxtest.Book{
		NoStyles: true,
		Parts:    []xlsxtest.Part{{Name: "xl/styles.xml", ContentType: ctypes.CTSpreadsheetmlStyles, Body: body}},
		Rels:     []string{`<Relationship Id="rIdS" Type="` + ctypes.RelStyles + `" Target="styles.xml"/>`},
		Sheets:   []xlsxtest.Sheet{{Name: "Sheet1", Rows: `<row r="3"><c r="A3" s="1"><v>45352</v></c></row>`}},
	}
}

// TestDefectiveStylesBlockOnlyStyleWrites (contract §10): a styles part
// that cannot be edited safely blocks only the writes that need a new
// style. An empty <styleSheet/> (apache-poi 47889.xlsx) takes a number
// into an unstyled cell and refuses a date, which needs a date format;
// a cellXfs entry naming a font the part lacks (calamine
// date_east_asian_explicit.xlsx) takes range.format of the format read
// shows as a no-op and refuses one that needs a new entry.
func TestDefectiveStylesBlockOnlyStyleWrites(t *testing.T) {
	xlsxtest.Skip(t, func() {
		refused := func(err error) bool {
			var e *cli.Error
			return errors.As(err, &e) && e.Code == cli.CodeUnreadableTarget && e.Path == "ops[0].at" && e.Detail != ""
		}
		empty, err := brokenStylesBook(`<styleSheet xmlns="`+xlsxtest.NSMain+`"/>`).Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		res, err := Run(empty, ops.NewPlan(&ops.CellSet{At: ops.AtCell("Sheet1!Z9"), Value: ops.Num(5)}), Options{DryRun: true})
		if err != nil || len(res.ChangedIDs) != 1 {
			t.Errorf("a number into an unstyled cell: %v", err)
		}
		if _, err := Run(empty, ops.NewPlan(&ops.CellSet{At: ops.AtCell("Sheet1!Z9"), Value: ops.DateOf("2024-03-01")}), Options{DryRun: true}); !refused(err) {
			t.Errorf("a date without a usable styles part: %v, want unreadable_target", err)
		}

		noFont, err := brokenStylesBook(`<styleSheet xmlns="`+xlsxtest.NSMain+`"><numFmts count="1"><numFmt numFmtId="164" formatCode="yyyy-mm-dd"/></numFmts>`+
			`<fonts count="0"/><cellXfs count="2"><xf numFmtId="0" fontId="0"/><xf numFmtId="164" fontId="0" applyNumberFormat="1"/></cellXfs></styleSheet>`).Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		res, err = Run(noFont, ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Sheet1!A3"), NumberFormat: ops.Ptr("yyyy-mm-dd")}), Options{DryRun: true})
		if err != nil || len(res.Parts) != 0 {
			t.Errorf("range.format of the format read shows: %v, parts %v; want a no-op", err, res)
		}
		if _, err := Run(noFont, ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Sheet1!A3"), Bold: ops.Ptr(true)}), Options{DryRun: true}); !refused(err) {
			t.Errorf("range.format that needs a new entry on a broken base: %v, want unreadable_target", err)
		}
	})
}
