package apply

import (
	"errors"
	"regexp"
	"slices"
	"strings"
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
// style. An empty <styleSheet/> (apache-poi 47889.xlsx) is not a defect
// (every child of CT_Stylesheet is optional): it takes a number into an
// unstyled cell, and a date applies, the missing lists added and the
// cell given the date style, as TestStylesWithoutCellXfs asserts
// (ruling C-batch3-1, superseding the earlier unreadable_target row;
// what Excel shows for unstyled cells of such a file before and after
// is Excel unconfirmed); a cellXfs entry naming a font the part lacks (calamine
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
		res, err = Run(empty, ops.NewPlan(&ops.CellSet{At: ops.AtCell("Sheet1!Z9"), Value: ops.DateOf("2024-03-01")}), Options{DryRun: true})
		if err != nil {
			t.Fatalf("a date into a workbook whose styleSheet is empty: %v, want it applied", err)
		}
		if !slices.Contains(res.Parts, "/xl/styles.xml") {
			t.Errorf("a date into an empty styleSheet changed %v, want /xl/styles.xml listed", res.Parts)
		}
		parts, err := xlsxtest.Parts(res.Output)
		if err != nil {
			t.Fatal(err)
		}
		styles := string(parts["xl/styles.xml"])
		if !strings.Contains(styles, `cellXfs count="2"`) {
			t.Errorf("cellXfs after a date, want count 2:\n%s", styles)
		}
		if xfs := regexp.MustCompile(`<xf [^>]*>`).FindAllString(styles[strings.Index(styles, "cellXfs"):], -1); len(xfs) != 2 || !strings.Contains(xfs[1], `numFmtId="14"`) {
			t.Errorf("cellXfs entries %q, want entry 1 with numFmtId 14", xfs)
		}
		if !strings.Contains(string(parts["xl/worksheets/sheet1.xml"]), `<c r="Z9" s="1"`) {
			t.Errorf("Z9 does not have the date style 1: %s", parts["xl/worksheets/sheet1.xml"])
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
