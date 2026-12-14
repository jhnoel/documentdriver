package apply

import (
	"bytes"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/integrity"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// noStylesBook is a workbook without a styles part (no part, override
// or relationship), as some generators and hand-built files are: a
// number, a shared string, a formula and an inline string, all with no
// s attribute.
func noStylesBook() xlsxtest.Book {
	return xlsxtest.Book{
		NoStyles: true,
		SST:      []string{"<t>Item</t>"},
		Sheets: []xlsxtest.Sheet{
			{Name: "Data", Dimension: "A1:C2",
				Rows: `<row r="1"><c r="A1"><v>1</v></c><c r="B1" t="s"><v>0</v></c><c r="C1"><f>A1*2</f><v>2</v></c></row>` +
					`<row r="2"><c r="A2" t="inlineStr"><is><t>x</t></is></c></row>`},
			{Name: "Other", Dimension: "A1", Rows: `<row r="1"><c r="A1"><v>5</v></c></row>`},
		}}
}

// writeNoStyles writes noStylesBook and returns its path and bytes.
func writeNoStyles(t *testing.T) (string, []byte) {
	t.Helper()
	p, err := noStylesBook().Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(p) //nolint:gosec // test input
	if err != nil {
		t.Fatal(err)
	}
	return p, data
}

// TestNoStylesFormat: range.format on a workbook with no styles part
// creates the minimal one (edit.DefaultStyles, its override and a
// workbook relationship) and writes the format; every other part is
// byte for byte the input's, read shows the format, and the run is
// atomic and deterministic.
func TestNoStylesFormat(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, before := writeNoStyles(t)
		p := ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Data!A1"), Bold: ops.Ptr(true)})
		out := filepath.Join(t.TempDir(), "out.xlsx")
		res, err := Run(in, p, Options{Out: out})
		if err != nil {
			t.Fatal(err)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		wantParts := []string{"/[Content_Types].xml", "/xl/_rels/workbook.xml.rels", "/xl/styles.xml", "/xl/worksheets/sheet1.xml"}
		if !slices.Equal(res.Parts, wantParts) {
			t.Errorf("parts %v, want %v", res.Parts, wantParts)
		}
		checkUntouched(t, before, written, res.Parts)
		// Read after write: A1 is bold; the other cells have no format.
		c, err := read.Cells(written, read.CellsRequest{Sheet: "sheet:Data", Styles: true}, read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		got, err := cli.Marshal(c.Styles)
		if err != nil {
			t.Fatal(err)
		}
		if string(got) != `[{"at":"Data!A1","bold":true}]` || len(c.Notes) != 0 {
			t.Errorf("styles %s notes %v", got, c.Notes)
		}
		pkg, err := opc.OpenBytes(written, opc.DefaultLimits())
		if err != nil {
			t.Fatal(err)
		}
		rels := partText(t, pkg, "/xl/_rels/workbook.xml.rels")
		if !strings.Contains(rels, `Type="`+ctypes.RelStyles+`" Target="styles.xml"/>`) {
			t.Errorf("workbook rels: %s", rels)
		}
		ct := partText(t, pkg, "/[Content_Types].xml")
		if !strings.Contains(ct, `<Override PartName="/xl/styles.xml" ContentType="`+ctypes.CTSpreadsheetmlStyles+`"/>`) {
			t.Errorf("content types: %s", ct)
		}
		// The new part is DefaultStyles plus the bold font and its xf:
		// entry 0, the format every untouched cell keeps, is the
		// default's.
		wantStyles := strings.NewReplacer(
			`<fonts count="1">`, `<fonts count="2">`,
			`</font></fonts>`, `</font><font><b/><sz val="11"/><name val="Calibri"/><family val="2"/></font></fonts>`,
			`<cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs>`,
			`<cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/></cellXfs>`,
		).Replace(edit.DefaultStyles(xlsxtest.NSMain))
		if got := partText(t, pkg, "/xl/styles.xml"); got != wantStyles {
			t.Errorf("styles.xml:\n%s\nwant\n%s", got, wantStyles)
		}
		// Only A1 gained a style; every other cell has none.
		if sh := partText(t, pkg, "/xl/worksheets/sheet1.xml"); strings.Count(sh, ` s="`) != 1 || !strings.Contains(sh, `<c r="A1" s="1">`) {
			t.Errorf("sheet1: %s", sh)
		}
		if f := integrity.Check(written); !f.Empty() {
			t.Errorf("integrity findings on the output: %v", f.Kinds())
		}
		// Sending the read back writes nothing (identity).
		identity(t, out, ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Data!A1"), Bold: ops.Ptr(true)}))
		// Deterministic.
		again := filepath.Join(t.TempDir(), "again.xlsx")
		if _, err := Run(in, p, Options{Out: again}); err != nil {
			t.Fatal(err)
		}
		if b, _ := os.ReadFile(again); !bytes.Equal(b, written) { //nolint:gosec // test output
			t.Error("a second run wrote different bytes")
		}
		checkAtomic(t, in, before, p)
	})
}

// partText is the text of part name of pkg.
func partText(t *testing.T, pkg *opc.Package, name string) string {
	t.Helper()
	pt, err := pkg.Part(name)
	if err != nil {
		t.Fatal(err)
	}
	b, err := pt.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// TestNoStylesRead: read and the integrity check take a workbook with no
// styles part as it is: read --detail styles shows no format and no
// note, numbers show as numbers, and the check finds nothing.
func TestNoStylesRead(t *testing.T) {
	_, data := writeNoStyles(t)
	c, err := read.Cells(data, read.CellsRequest{Sheet: "sheet:Data", Styles: true}, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	got, err := cli.Marshal(c.Styles)
	if err != nil {
		t.Fatal(err)
	}
	if string(got) != `[]` || len(c.Notes) != 0 {
		t.Errorf("styles %s notes %v", got, c.Notes)
	}
	if v := cellsOf(t, data, "Data!A1:C1", model.ViewCells); v != `{"A1":1,"B1":"Item","C1":{"f":"=A1*2","v":2}}` {
		t.Errorf("cells %s", v)
	}
	if b := bookFacts(t, data); b != "Data,Other" {
		t.Errorf("book %s", b)
	}
	if f := integrity.Check(data); !f.Empty() {
		t.Errorf("integrity findings: %v", f.Kinds())
	}
}

// TestNoStylesNoOp: plans that need no new style leave a workbook with
// no styles part without one: a format that is already the default
// writes nothing at all, and a value write adds no styles part.
func TestNoStylesNoOp(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := writeNoStyles(t)
		identity(t, in, ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Data!A1:C2"), Bold: ops.Ptr(false), Border: ops.Ptr("none"), Valign: ops.Ptr("bottom")}))
		// A default whole-column format adds no styles part. (It does
		// write an empty <col> today, with or without a styles part: a
		// pre-existing gap of whole-column range.format, not checked
		// here.)
		for _, p := range []*ops.Plan{
			ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Data!B:B"), Italic: ops.Ptr(false)}),
			ops.NewPlan(&ops.CellSet{At: ops.AtCell("Data!D1"), Value: ops.Num(3)}),
		} {
			res, err := Run(in, p, Options{DryRun: true})
			if err != nil {
				t.Fatal(err)
			}
			if slices.Contains(res.Parts, "/xl/styles.xml") || slices.Contains(res.Parts, "/[Content_Types].xml") {
				t.Errorf("%s added a styles part: %v", p.Ops[0].Name, res.Parts)
			}
		}
	})
}

// TestNoStylesWrites: the other writes that need a style work on a
// workbook with no styles part: a date (it needs a date format), a
// whole-column format, and two formats in one plan, which share the
// one new part.
func TestNoStylesWrites(t *testing.T) {
	xlsxtest.Skip(t, func() {
		cases := []struct {
			name  string
			plan  *ops.Plan
			reads map[string]string
		}{
			{"cell.set date", ops.NewPlan(&ops.CellSet{At: ops.AtCell("Data!D1"), Value: ops.DateOf("2024-03-01")}),
				map[string]string{"cells Data!D1": `{"D1":{"date":"2024-03-01"}}`}},
			{"range.format column", ops.NewPlan(&ops.RangeFormat{At: ops.AtRange("Other!B:B"), Fill: ops.Ptr("ddebf7")}),
				map[string]string{"part xl/styles.xml": `<fill><patternFill patternType="solid"><fgColor rgb="FFDDEBF7"/>`}},
			{"two formats", ops.NewPlan(
				&ops.RangeFormat{At: ops.AtRange("Data!A1"), NumberFormat: ops.Ptr("0.000")},
				&ops.RangeFormat{At: ops.AtRange("Other!A1"), Italic: ops.Ptr(true)}),
				map[string]string{"part xl/styles.xml": `formatCode="0.000"`, "part xl/worksheets/sheet1.xml": `<c r="A1" s="1">`}},
		}
		for _, c := range cases {
			t.Run(c.name, func(t *testing.T) {
				in, before := writeNoStyles(t)
				out := filepath.Join(t.TempDir(), "out.xlsx")
				res, err := Run(in, c.plan, Options{Out: out})
				if err != nil {
					t.Fatal(err)
				}
				written, err := os.ReadFile(out) //nolint:gosec // test output
				if err != nil {
					t.Fatal(err)
				}
				if !slices.Contains(res.Parts, "/xl/styles.xml") {
					t.Errorf("parts %v", res.Parts)
				}
				checkUntouched(t, before, written, res.Parts)
				checkReads(t, written, c.reads)
				if f := integrity.Check(written); !f.Empty() {
					t.Errorf("integrity findings on the output: %v", f.Kinds())
				}
				checkAtomic(t, in, before, c.plan)
			})
		}
	})
}

// TestNoStylesRefusals: a Strict workbook with no styles part still
// refuses (the tool writes no Strict part), and a target cell whose
// style index the missing part cannot have is unreadable_target.
func TestNoStylesRefusals(t *testing.T) {
	xlsxtest.Skip(t, func() {
		strict := noStylesBook()
		strict.Strict = true
		bad := noStylesBook()
		bad.Sheets[1].Rows = `<row r="1"><c r="A1" s="3"><v>5</v></c></row>`
		for _, c := range []struct {
			name string
			book xlsxtest.Book
			at   string
			want string
		}{
			{"strict", strict, "Data!A1", "unreadable_target ops[0].at: the workbook has no styles part"},
			{"style out of range", bad, "Other!A1", "unreadable_target ops[0].at"},
		} {
			t.Run(c.name, func(t *testing.T) {
				in, err := c.book.Write(t.TempDir(), "in.xlsx")
				if err != nil {
					t.Fatal(err)
				}
				_, err = Run(in, ops.NewPlan(&ops.RangeFormat{At: ops.AtRange(c.at), Bold: ops.Ptr(true)}), Options{DryRun: true})
				if err == nil || !strings.HasPrefix(err.Error(), c.want) {
					t.Errorf("err %v, want %s", err, c.want)
				}
			})
		}
	})
}
