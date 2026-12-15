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

// noCellXfsBook is a workbook whose styles part is body (written as
// xl/styles.xml with its relationship), a styleSheet without cellXfs,
// with cell A3 of style 1, which names an entry the part lacks.
func noCellXfsBook(t *testing.T, body string) string {
	t.Helper()
	path, err := xlsxtest.Book{
		NoStyles: true,
		Parts:    []xlsxtest.Part{{Name: "xl/styles.xml", ContentType: ctypes.CTSpreadsheetmlStyles, Body: body}},
		Rels:     []string{`<Relationship Id="rIdS" Type="` + ctypes.RelStyles + `" Target="styles.xml"/>`},
		Sheets:   []xlsxtest.Sheet{{Name: "Sheet1", Rows: `<row r="3"><c r="A3" s="1"><v>45352</v></c></row>`}},
	}.Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return path
}

// TestStylesWithoutCellXfs (contract §10; calamine
// nonstandard-xml-ns-prefix.xlsx, apache-poi 47889.xlsx and closedxml
// EmptyStyles.xlsx have a styleSheet with no children): a styles part
// without cellXfs is a defect only for a cell that names an entry.
// cell.set of a number into an unstyled cell writes no style; a date,
// which needs a date format, adds the lists the part lacks with the
// entries of xlsx create's blank workbook (DefaultStyles: cellXfs entry
// 0 is the format every unstyled cell already has) and appends its own
// entry after them; range.format of A3, whose style 1 is not there, is
// unreadable_target.
func TestStylesWithoutCellXfs(t *testing.T) {
	mc := `xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="x14ac" xmlns:x14ac="http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac"`
	for name, body := range map[string]string{
		"empty":     `<styleSheet xmlns="` + xlsxtest.NSMain + `"/>`,
		"prefixed":  `<x:styleSheet xmlns:x="` + xlsxtest.NSMain + `"></x:styleSheet>`,
		"ignorable": `<styleSheet xmlns="` + xlsxtest.NSMain + `" ` + mc + `>` + "\n" + `</styleSheet>`,
	} {
		t.Run(name, func(t *testing.T) {
			in := noCellXfsBook(t, body)
			res, err := Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("Sheet1!Z9"), Value: ops.Num(5)}), Options{DryRun: true})
			if err != nil {
				t.Fatalf("a number into an unstyled cell: %v", err)
			}
			if slices.Contains(res.Parts, "/xl/styles.xml") {
				t.Errorf("a number into an unstyled cell changed %v, want no styles part", res.Parts)
			}

			res, err = Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("Sheet1!Z9"), Value: ops.DateOf("2024-03-01")}), Options{DryRun: true})
			if err != nil {
				t.Fatalf("a date: %v", err)
			}
			parts, err := xlsxtest.Parts(res.Output)
			if err != nil {
				t.Fatal(err)
			}
			styles := string(parts["xl/styles.xml"])
			// The lists in CT_Stylesheet's order, each with its count.
			lists := regexp.MustCompile(`<(?:x:)?(fonts|fills|borders|cellStyleXfs|cellXfs|cellStyles) count="(\d+)"`).FindAllStringSubmatch(styles, -1)
			var got []string
			for _, l := range lists {
				got = append(got, l[1]+"="+l[2])
			}
			if want := "fonts=1,fills=2,borders=1,cellStyleXfs=1,cellXfs=2,cellStyles=1"; strings.Join(got, ",") != want {
				t.Errorf("styles lists %v, want %s:\n%s", got, want, styles)
			}
			xfs := regexp.MustCompile(`<(?:x:)?xf [^>]*>`).FindAllString(styles[strings.Index(styles, "cellXfs"):], -1)
			if len(xfs) != 2 || !strings.Contains(xfs[0], `numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"`) || !strings.Contains(xfs[1], `numFmtId="14"`) {
				t.Errorf("cellXfs entries %q, want the default entry 0 and a date entry 1", xfs)
			}
			if !strings.Contains(string(parts["xl/worksheets/sheet1.xml"]), `<c r="Z9" s="1"`) {
				t.Errorf("Z9 does not have the date style 1: %s", parts["xl/worksheets/sheet1.xml"])
			}

			_, err = Run(in, ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Sheet1!A3"), Bold: ops.Ptr(true)}), Options{DryRun: true})
			var e *cli.Error
			if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != "ops[0].at" || !strings.Contains(e.Detail, "style 1 is not in cellXfs") {
				t.Errorf("range.format of a cell whose style is not there: %v, want unreadable_target", err)
			}
		})
	}
}
