package apply

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Documents with defects (contract §10): a defect elsewhere never
// blocks; only the op's own target is unreadable_target (designer rows;
// frozen).

func TestDefectsElsewhereNeverBlock(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
			{Name: "Good", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
			{Name: "Bad", Rows: `<row r="2"/><row r="1"/>`}, // rows out of order
		}}
		in, err := b.Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		if _, err := Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("Good!B1"), Value: ops.Num(2)}), Options{DryRun: true}); err != nil {
			t.Errorf("an edit of a good sheet was blocked: %v", err)
		}
		_, err = Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("Bad!B1"), Value: ops.Num(2)}), Options{DryRun: true})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != "ops[0].at" || e.Detail == "" {
			t.Errorf("an edit of the bad sheet: %v", err)
		}
	})
}

// TestDefectMovedBySheetReorder: a duplicate name the input already has
// in a sheet's scope stays the same defect when sheet.reorder moves
// that sheet and renumbers its localSheetId (libreoffice tdf100034.xlsx
// stores _xlnm.Print_Area twice for its second sheet): never blocked.
func TestDefectMovedBySheetReorder(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{
			DefinedNames: `<definedName name="_xlnm.Print_Area" localSheetId="1">B!$A$1</definedName><definedName name="_xlnm.Print_Area" localSheetId="1">B!$A$1</definedName>`,
			Sheets:       []xlsxtest.Sheet{{Name: "A"}, {Name: "B"}},
		}
		in, err := b.Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		if _, err := Run(in, ops.NewPlan(&ops.SheetReorder{At: ops.AtSheet("sheet:A"), To: ops.AtSheet("sheet:B"), Position: ops.After}), Options{DryRun: true}); err != nil {
			t.Errorf("moving a sheet past one with a duplicate name: %v", err)
		}
		// A duplicate the plan makes is still refused.
		_, err = Run(in, ops.NewPlan(&ops.NameAdd{Name: "X", RefersTo: "=1"}, &ops.NameAdd{Name: "x", RefersTo: "=2"}), Options{DryRun: true})
		if err == nil {
			t.Error("a new duplicate name was not refused")
		}
	})
}

// strictRels returns b written with the workbook's and sheets'
// relationships of the given last segments (styles, table, calcChain)
// in the Strict vocabulary, as Strict files store them (calamine
// strict_iso_paths.xlsx: http://purl.oclc.org/ooxml/officeDocument/relationships/styles),
// and the styles part's first border with Strict's start and end.
func strictRels(t *testing.T, b xlsxtest.Book, kinds ...string) string {
	t.Helper()
	const transitional, strict = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/", "http://purl.oclc.org/ooxml/officeDocument/relationships/"
	return rewritten(t, b, func(name, body string) string {
		if strings.HasSuffix(name, ".rels") {
			for _, k := range kinds {
				body = strings.ReplaceAll(body, `Type="`+transitional+k+`"`, `Type="`+strict+k+`"`)
			}
		}
		if name == "xl/styles.xml" {
			body = strings.Replace(body, "<border><left/><right/>", "<border><start/><end/>", 1)
		}
		return body
	})
}

// TestStrictRelationships: parts a Strict workbook names with Strict
// relationship types are found by the writes: the styles part
// (range.format, which writes Strict's start and end edges), a table
// (a row insert above it moves its range) and the calculation chain
// (removed when a formula is written).
func TestStrictRelationships(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{Strict: true, CalcChain: `<c r="A2" i="1"/>`, Sheets: []xlsxtest.Sheet{{
			Name: "S", Rows: `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><f>A1</f><v>1</v></c></row><row r="3"><c r="A3" t="inlineStr"><is><t>H</t></is></c></row><row r="4"><c r="A4"><v>2</v></c></row>`,
			Tables: []string{`<table id="1" name="T" displayName="T" ref="A3:A4"><autoFilter ref="A3:A4"/><tableColumns count="1"><tableColumn id="1" name="H"/></tableColumns><tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`},
		}}}
		in := strictRels(t, b, "styles", "table", "calcChain")
		out := filepath.Join(t.TempDir(), "out.xlsx")
		if _, err := Run(in, ops.NewPlan(
			&ops.RangeFormat{At: ops.AtRange("S!A1"), Border: ops.Ptr("thin")},
			&ops.RowInsert{At: ops.AtRows("S!1:1"), Position: ops.Before},
			&ops.CellSet{At: ops.AtCell("S!B1"), Value: ops.Fx("=A2")}), Options{Out: out}); err != nil {
			t.Fatalf("a Strict workbook: %v", err)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		got, err := xlsxtest.Parts(written)
		if err != nil {
			t.Fatal(err)
		}
		if st := string(got["xl/styles.xml"]); !strings.Contains(st, `<start style="thin">`) {
			t.Errorf("styles: %s", st)
		}
		if tb := string(got["xl/tables/table1.xml"]); !strings.Contains(tb, `ref="A4:A5"`) {
			t.Errorf("table: %s", tb)
		}
		if _, ok := got["xl/calcChain.xml"]; ok {
			t.Error("the calculation chain stayed")
		}
	})
}

// rewritten returns the path of b written with every part's body passed
// through edit (name without the leading slash), for defects
// xlsxtest.Book does not model.
func rewritten(t *testing.T, b xlsxtest.Book, edit func(name, body string) string) string {
	t.Helper()
	in, err := b.Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(in) //nolint:gosec // test input
	if err != nil {
		t.Fatal(err)
	}
	parts, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	var members []opc.ZipMember
	for _, name := range slices.Sorted(maps.Keys(parts)) {
		members = append(members, opc.ZipMember{Name: name, Body: edit(name, string(parts[name]))})
	}
	z, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(in, z, 0o600); err != nil {
		t.Fatal(err)
	}
	return in
}

// relsOnSheetEntries returns b written with the workbook's root not
// declaring the relationships namespace and each <sheet> entry
// declaring it itself, as apache-poi 59021.xlsx and
// 59746_NoRowNums.xlsx store it.
func relsOnSheetEntries(t *testing.T, b xlsxtest.Book) string {
	t.Helper()
	return rewritten(t, b, func(name, body string) string {
		if name != "xl/workbook.xml" {
			return body
		}
		ns := xlsxtest.NSRel
		if b.Strict {
			ns = "http://purl.oclc.org/ooxml/officeDocument/relationships"
		}
		body = strings.Replace(body, ` xmlns:r="`+xlsxtest.NSRel+`"`, "", 1)
		return strings.ReplaceAll(body, `"/></sheets>`, `" xmlns:r="`+ns+`"/></sheets>`)
	})
}

// TestSheetAddUndeclaredRelNamespace: a workbook whose root does not
// declare the relationships namespace (each sheet entry declares its
// own) takes sheet.add: the new entry declares the namespace itself,
// Strict's in a Strict workbook, and the new sheet reads back.
func TestSheetAddUndeclaredRelNamespace(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, strict := range []bool{false, true} {
			b := xlsxtest.Book{Strict: strict, Sheets: []xlsxtest.Sheet{{Name: "A"}}}
			in := relsOnSheetEntries(t, b)
			if wb := partOf(t, fileOf(t, in), "xl/workbook.xml"); strings.Contains(wb, `<workbook xmlns="`+map[bool]string{false: xlsxtest.NSMain, true: xlsxtest.NSStrict}[strict]+`" xmlns:r`) || !strings.Contains(wb, `xmlns:r=`) {
				t.Fatalf("fixture: %s", wb)
			}
			out := filepath.Join(t.TempDir(), "out.xlsx")
			if _, err := Run(in, ops.NewPlan(&ops.SheetAdd{Name: "New"}, &ops.CellSet{At: ops.AtCell("New!A1"), Value: ops.Num(7)}), Options{Out: out}); err != nil {
				t.Fatalf("strict %v: sheet.add: %v", strict, err)
			}
			ns := xlsxtest.NSRel
			if strict {
				ns = "http://purl.oclc.org/ooxml/officeDocument/relationships"
			}
			if wb := partOf(t, fileOf(t, out), "xl/workbook.xml"); !strings.Contains(wb, `<sheet name="New" sheetId="2" r:id="`) || !strings.Contains(wb, `xmlns:r="`+ns+`"/></sheets>`) {
				t.Errorf("strict %v: workbook: %s", strict, wb)
			}
			got, err := read.Workbook(fileOf(t, out), read.Options{})
			if err != nil || len(got.Sheets) != 2 || got.Sheets[1].Name != "New" {
				t.Errorf("strict %v: read back: %v %+v", strict, err, got)
			}
		}
	})
}

// fileOf returns the bytes of the file at path.
func fileOf(t *testing.T, path string) []byte {
	t.Helper()
	data, err := os.ReadFile(path) //nolint:gosec // test file
	if err != nil {
		t.Fatal(err)
	}
	return data
}

// TestWorksheetUndeclaredRelNamespace: a worksheet whose root does not
// declare the relationships namespace takes the ops that write an r:id
// into it (comment.add's legacyDrawing, range.set_hyperlink's
// hyperlink): each new element declares the namespace itself.
func TestWorksheetUndeclaredRelNamespace(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "A", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`}}}
		in := rewritten(t, b, func(name, body string) string {
			if name == "xl/worksheets/sheet1.xml" {
				return strings.Replace(body, ` xmlns:r="`+xlsxtest.NSRel+`"`, "", 1)
			}
			return body
		})
		out := filepath.Join(t.TempDir(), "out.xlsx")
		if _, err := Run(in, ops.NewPlan(
			&ops.CommentAdd{At: ops.AtCell("A!A1"), Text: "note", Author: "me"},
			&ops.RangeSetHyperlink{At: ops.AtRange("A!B2"), URL: ops.Ptr("https://example.com/")}), Options{Out: out}); err != nil {
			t.Fatalf("apply: %v", err)
		}
		ws := partOf(t, fileOf(t, out), "xl/worksheets/sheet1.xml")
		for _, want := range []string{`<legacyDrawing xmlns:r="` + xlsxtest.NSRel + `" r:id=`, `<hyperlink xmlns:r="` + xlsxtest.NSRel + `" ref="B2" r:id=`} {
			if !strings.Contains(ws, want) {
				t.Errorf("worksheet lacks %s: %s", want, ws)
			}
		}
	})
}
