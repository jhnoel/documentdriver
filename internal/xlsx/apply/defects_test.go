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
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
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

// TestContentTypesUnregistrable: a content types stream no part can be
// registered in (one that does not parse, as apache-poi 54764-2.xlsx's
// undefined entity reference; one whose root is not Types) refuses,
// up front with unreadable_target at the op, every op that would add a
// part: sheet.add, comment.add (comments, VML and the sheet's
// relationships), range.set_hyperlink with a url on a sheet without a
// relationships part, range.format on a workbook without styles, and
// document.set_properties on one without core properties; and the ops
// that read the stream to drop or find parts (sheet.delete,
// sheet.rename). An edit that touches no part's type still saves
// (contract section 10).
func TestContentTypesUnregistrable(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for name, ct := range map[string]func(string) string{
			"undefined entity": func(s string) string {
				return strings.Replace(s, `</Types>`, `<Override PartName="/&lol;.xml" ContentType="text/xml"/></Types>`, 1)
			},
			"root not Types": func(s string) string {
				return strings.ReplaceAll(strings.ReplaceAll(s, `<Types `, `<Typez `), `</Types>`, `</Typez>`)
			},
		} {
			b := xlsxtest.Book{NoStyles: true, Sheets: []xlsxtest.Sheet{{Name: "A", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`}, {Name: "B"}}}
			in := rewritten(t, b, func(part, body string) string {
				if part == "[Content_Types].xml" {
					return ct(body)
				}
				return body
			})
			for _, c := range []struct {
				op    ops.Spec
				path  string
				parse bool // only when the stream does not parse
			}{
				{&ops.SheetAdd{Name: "New"}, "ops[1]", false},
				{&ops.CommentAdd{At: ops.AtCell("A!A1"), Text: "note", Author: "me"}, "ops[1]", false},
				{&ops.RangeSetHyperlink{At: ops.AtRange("A!B2"), URL: ops.Ptr("https://example.com/")}, "ops[1].at", false},
				{&ops.RangeFormat{At: ops.AtRange("A!A1"), Bold: ops.Ptr(true)}, "ops[1].at", false},
				{&ops.DocumentSetProperties{Title: ops.Ptr("T")}, "ops[1]", false},
				// Dropping a part's override, and finding every part that
				// can name a sheet,
				// need the stream to parse (a root that is not Types reads
				// as declaring nothing).
				{&ops.SheetDelete{At: ops.AtSheet("sheet:B")}, "ops[1]", true},
				{&ops.SheetRename{At: ops.AtSheet("sheet:B"), Name: "C"}, "ops[1]", true},
			} {
				if c.parse && name != "undefined entity" {
					continue
				}
				_, err := Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("A!C3"), Value: ops.Num(2)}, c.op), Options{DryRun: true})
				var e *cli.Error
				if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != c.path || !strings.Contains(e.Detail, "[Content_Types].xml") || strings.Contains(e.Message+e.Detail, "opc:") {
					t.Errorf("%s: %T: %v (%+v)", name, c.op, err, e)
				}
			}
			out := filepath.Join(t.TempDir(), "out.xlsx")
			if _, err := Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("A!C3"), Value: ops.Num(2)}), Options{Out: out}); err != nil {
				t.Errorf("%s: an edit that adds no part: %v", name, err)
			} else if got := partOf(t, fileOf(t, out), "[Content_Types].xml"); got != partOf(t, fileOf(t, in), "[Content_Types].xml") {
				t.Errorf("%s: the content types changed: %s", name, got)
			}
		}
	})
}

// rootWorkbook is a workbook package keeping its parts at the package
// root, as calamine minimal_package.xlsx does: /workbook.xml with one
// sheet, Sheet1, whose part is /sheet1.xml (A1 holds 1).
func rootWorkbook(t *testing.T) []byte {
	t.Helper()
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n"
	rels := func(body string) string {
		return decl + `<Relationships xmlns="` + sml.NSPackageRel + `">` + body + `</Relationships>`
	}
	data, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: decl + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/>` +
			`<Override PartName="/workbook.xml" ContentType="` + ctypes.CTSpreadsheetmlSheetMain + `"/><Override PartName="/sheet1.xml" ContentType="` + ctypes.CTSpreadsheetmlWorksheet + `"/></Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: rels(`<Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="workbook.xml"/>`)},
		opc.ZipMember{Name: "workbook.xml", Body: decl + `<workbook xmlns="` + sml.NSMain + `" xmlns:r="` + sml.NSRel + `"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>`},
		opc.ZipMember{Name: "_rels/workbook.xml.rels", Body: rels(`<Relationship Id="rId1" Type="` + ctypes.RelWorksheet + `" Target="sheet1.xml"/>`)},
		opc.ZipMember{Name: "sheet1.xml", Body: decl + `<worksheet xmlns="` + sml.NSMain + `"><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData></worksheet>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	return data
}

// TestSheetAddWorkbookAtRoot: a workbook part at the package root (as
// calamine minimal_package.xlsx keeps workbook.xml and sheet1.xml) takes
// sheet.add: the new sheet goes beside the workbook, its relationship
// resolves to it, and a cell set on it reads back. The new sheet's
// relationship must not target a part the plan never added.
func TestSheetAddWorkbookAtRoot(t *testing.T) {
	data := rootWorkbook(t)
	dir := t.TempDir()
	in, out := filepath.Join(dir, "in.xlsx"), filepath.Join(dir, "out.xlsx")
	if err := os.WriteFile(in, data, 0o600); err != nil {
		t.Fatal(err)
	}
	p := ops.NewPlan(&ops.SheetAdd{Name: "New"}, &ops.CellSet{At: ops.AtCell("New!A1"), Value: ops.Num(5)})
	if _, err := Run(in, p, Options{Out: out}); err != nil {
		t.Fatalf("sheet.add: %v", err)
	}
	pkg, err := opc.Open(out)
	if err != nil {
		t.Fatal(err)
	}
	defer pkg.Close()
	wr, err := pkg.Rels("/workbook.xml")
	if err != nil {
		t.Fatal(err)
	}
	for _, r := range wr.All() {
		name, err := wr.TargetPart(r)
		if err != nil || !pkg.Has(name) {
			t.Errorf("relationship %s targets %s, which the package does not hold (%v)", r.ID, name, err)
		}
	}
	b, err := os.ReadFile(out)
	if err != nil {
		t.Fatal(err)
	}
	wb, err := read.Workbook(b, read.Options{})
	if err != nil || len(wb.Sheets) != 2 || wb.Sheets[1].Name != "New" || len(wb.Notes) != 0 {
		t.Fatalf("read back: %+v (%v)", wb, err)
	}
}

// TestSheetDuplicateWorkbookAtRoot: sheet.duplicate in a package whose
// workbook part is at the root (rootWorkbook) puts the copy beside the
// workbook, at /worksheets/sheet1.xml (/sheet1.xml is the source), with
// the source's bytes; the workbook's relationships resolve to exactly
// the source and the copy; the parts listed are the content types, the
// workbook, its relationships and the copy; checkDuplicateParts holds;
// and the copy reads back with A1 1.
func TestSheetDuplicateWorkbookAtRoot(t *testing.T) {
	data := rootWorkbook(t)
	dir := t.TempDir()
	in, out := filepath.Join(dir, "in.xlsx"), filepath.Join(dir, "out.xlsx")
	if err := os.WriteFile(in, data, 0o600); err != nil {
		t.Fatal(err)
	}
	res, err := Run(in, dupPlan("Sheet1", "Copy", ""), Options{Out: out})
	if err != nil {
		t.Fatalf("sheet.duplicate: %v", err)
	}
	wantParts := []string{"/[Content_Types].xml", "/_rels/workbook.xml.rels", "/workbook.xml", "/worksheets/sheet1.xml"}
	if !slices.Equal(res.Parts, wantParts) {
		t.Errorf("parts %q, want %q", res.Parts, wantParts)
	}
	written, err := os.ReadFile(out) //nolint:gosec // test output
	if err != nil {
		t.Fatal(err)
	}
	checkDuplicateParts(t, data, written, res.Parts)
	pkg, err := opc.Open(out)
	if err != nil {
		t.Fatal(err)
	}
	defer pkg.Close() //nolint:errcheck // read only
	wr, err := pkg.Rels("/workbook.xml")
	if err != nil {
		t.Fatal(err)
	}
	var targets []string
	for _, r := range wr.All() {
		name, err := wr.TargetPart(r)
		if err != nil || !pkg.Has(name) {
			t.Errorf("relationship %s targets %s, which the package does not hold (%v)", r.ID, name, err)
		}
		targets = append(targets, name)
	}
	slices.Sort(targets)
	if want := []string{"/sheet1.xml", "/worksheets/sheet1.xml"}; !slices.Equal(targets, want) {
		t.Errorf("workbook relationships target %q, want %q", targets, want)
	}
	parts, err := xlsxtest.Parts(written)
	if err != nil {
		t.Fatal(err)
	}
	if string(parts["worksheets/sheet1.xml"]) != string(parts["sheet1.xml"]) {
		t.Errorf("the copy's part is not the source's bytes: %q", parts["worksheets/sheet1.xml"])
	}
	c, err := read.Cells(written, read.CellsRequest{Range: "Copy!A1"}, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	if got, err := cli.Marshal(c.Cells); err != nil || string(got) != `{"A1":1}` {
		t.Errorf("Copy!A1 reads %s (%v), want {\"A1\":1}", got, err)
	}
}
