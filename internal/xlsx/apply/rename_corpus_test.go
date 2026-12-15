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
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestRenameCorpus renames the first sheet of every corpus workbook
// (sheet.rename through ParsePlan and Run with the real gate) and checks
// that no formula anywhere in a saved output still names the old sheet:
// cell, conditional formatting and data validation formulas, hyperlink
// locations, defined names, table column formulas, every extLst
// formula, chart and chartEx series, drawing text links and
// hyperlinks, and form control formulas (staleRefs). A refusal must be
// a contract code. It logs, by kind, how many files had a reference of
// that kind that the rename rewrote, and the refusals by code and
// detail.
func TestRenameCorpus(t *testing.T) {
	dir := xlsxCorpus(t)
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	files := corpustest.Files(xlsxFiles(dir), dir)
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		data, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		wb, err := read.Workbook(data, read.Options{})
		if err != nil || len(wb.Sheets) == 0 {
			(*r)["no summary"]++
			return
		}
		old := wb.Sheets[0].Name
		p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"sheet.rename","at":` + q(model.SheetID(old)) + `,"name":"DD renamed"}]}`))
		if len(errs) > 0 {
			(*r)["plan "+errs[0].Code]++
			return
		}
		out := filepath.Join(t.TempDir(), "out.xlsx")
		got, err := Run(f.Path, p, Options{Out: out})
		if err != nil {
			var e *cli.Error
			if !errors.As(err, &e) || !corpusRefusals[e.Code] {
				t.Errorf("rename: %v", err)
				(*r)["BUG"]++
				return
			}
			(*r)["refused "+e.Code+": "+classify(e)]++
			return
		}
		(*r)["ok"]++
		if got.Saved == "" {
			return
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if zipReadable(data) {
			checkUntouched(t, data, written, got.Parts)
		}
		before, skippedIn, err := staleRefs(data, old)
		if err != nil {
			(*r)["input not a readable zip"]++
			return
		}
		if len(skippedIn) > 0 {
			(*r)["input with a part that does not lex"]++
		}
		for _, k := range slices.Sorted(maps.Keys(before)) {
			(*r)["rewritten "+k]++
		}
		after, skipped, err := staleRefs(written, old)
		if err != nil {
			t.Fatalf("output not scanned: %v", err)
		}
		for _, k := range slices.Sorted(maps.Keys(skipped)) {
			if !skippedIn[k] {
				t.Errorf("output part %s does not lex", k)
			}
		}
		for _, k := range slices.Sorted(maps.Keys(after)) {
			t.Errorf("%d %s reference(s) still name sheet %q", after[k], k, old)
		}
	})
	if corpustest.Sharded() {
		return
	}
	total := map[string]int{}
	for _, r := range res {
		for k, n := range r.Value {
			total[k] += n
		}
	}
	for _, k := range slices.Sorted(maps.Keys(total)) {
		t.Logf("%-70s %d", k, total[k])
	}
}

// formulaElements are the elements whose text is a formula, by local
// name; the x:Fmla* elements of VML are matched by prefix.
var formulaElements = map[string]bool{
	"f": true, "formula": true, "formula1": true, "formula2": true,
	"calculatedColumnFormula": true, "totalsRowFormula": true, "definedName": true,
}

// formulaAttrs are the attributes whose value is a formula or a
// reference: hyperlink@location, a shape's textlink, a form control's
// formulas.
var formulaAttrs = []string{"location", "textlink", "fmlaLink", "fmlaRange", "fmlaGroup", "fmlaTxbx"}

// staleRefs counts, by kind (the part's folder, the element or
// attribute, and "ext" inside an extLst), the formula texts of a
// package that reference sheet old: formulaElements' text, formulaAttrs'
// values and relationship targets "#location". Shared strings, document
// properties and revision logs (history, not references) are skipped.
// Parts are walked as xmlscan tokens, not trees, so that VML (not
// well-formed) is read too; skipped are the parts xmlscan cannot lex.
func staleRefs(pkg []byte, old string) (out map[string]int, skipped map[string]bool, err error) {
	parts, err := xlsxtest.Parts(pkg)
	if err != nil {
		return nil, nil, err
	}
	out, skipped = map[string]int{}, map[string]bool{}
	for name, body := range parts {
		if strings.HasPrefix(name, "docProps/") || strings.HasPrefix(name, "xl/revisions/") || strings.HasSuffix(name, "sharedStrings.xml") {
			continue
		}
		ext := filepath.Ext(name)
		if ext != ".xml" && ext != ".rels" && ext != ".vml" {
			continue
		}
		if !staleRefsOf(name, string(body), old, out) {
			skipped[name] = true
		}
	}
	return out, skipped, nil
}

// staleRefsOf adds part name's (src its text) references to old to out,
// by kind, for staleRefs; false when xmlscan cannot lex src (what was
// counted before the fault stays).
func staleRefsOf(name, src, old string, out map[string]int) bool {
	folder := filepath.Base(filepath.Dir(name))
	inExt, open := 0, ""
	for i := 0; i < len(src); {
		tok, err := xmlscan.Next(src, i)
		if err != nil {
			return false
		}
		i = tok.End
		switch tok.Kind {
		case xmlscan.StartTag, xmlscan.EmptyTag:
			local := tok.Local(src)
			if local == "extLst" && tok.Kind == xmlscan.StartTag {
				inExt++
			}
			open = ""
			if tok.Kind == xmlscan.StartTag && (formulaElements[local] || strings.HasPrefix(local, "Fmla")) {
				open = local
			}
			attrs := formulaAttrs
			if local == "Relationship" {
				attrs = []string{"Target"}
			}
			for _, a := range attrs {
				v, ok := xmlscan.FindAttr(src, tok, a)
				if !ok {
					continue
				}
				text := xmlscan.DecodeAttr(v.Raw(src))
				if local == "Relationship" {
					var hash bool
					if text, hash = strings.CutPrefix(text, "#"); !hash {
						continue
					}
				}
				if refersTo(text, old) {
					out[refKind(folder, local+"@"+a, inExt)]++
				}
			}
		case xmlscan.EndTag:
			if tok.Local(src) == "extLst" && inExt > 0 {
				inExt--
			}
			open = ""
		case xmlscan.Text, xmlscan.CData:
			if open == "" {
				continue
			}
			text := src[tok.Start:tok.End]
			if tok.Kind == xmlscan.CData {
				text = text[9 : len(text)-3]
			} else {
				text = xmlscan.DecodeText(text)
			}
			if refersTo(text, old) {
				out[refKind(folder, open, inExt)]++
			}
		}
	}
	return true
}

// refKind is staleRefs' kind for a reference in folder at what (an
// element or element@attribute), inside an extLst when inExt > 0.
func refKind(folder, what string, inExt int) string {
	if inExt > 0 {
		what = "ext " + what
	}
	return folder + " " + what
}

// refersTo reports whether formula text names sheet old (ignoring case)
// as a sheet prefix of this workbook, at either end of a 3-D span. It is
// the test's own oracle, by token prefixes, not the rename kernel.
func refersTo(text, old string) bool {
	if !strings.Contains(text, "!") {
		return false
	}
	for _, tok := range formula.Lex(text) {
		switch tok.Kind {
		case formula.Ref, formula.Name, formula.Func:
		default:
			continue
		}
		if pre, _, ok := formula.SplitQualified(tok.Text); ok && !pre.HasBook {
			if strings.EqualFold(pre.First, old) || strings.EqualFold(pre.Last, old) {
				return true
			}
		}
	}
	return false
}

// TestRenameRefsEndToEnd renames a sheet that another sheet's table
// column formulas and x14 extension formulas (a conditional format, a
// data validation, a sparkline) read, through Run with the real gate:
// the save succeeds, the parts it lists are the only ones changed, and
// staleRefs finds every one of those references before and none after.
func TestRenameRefsEndToEnd(t *testing.T) {
	b := renameEndToEndBook()
	in, err := b.Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(in) //nolint:gosec // test input
	if err != nil {
		t.Fatal(err)
	}
	before, _, err := staleRefs(data, "Old Name")
	if err != nil {
		t.Fatal(err)
	}
	want := map[string]int{"tables calculatedColumnFormula": 1, "worksheets f": 1, "worksheets ext f": 3}
	if !maps.Equal(before, want) {
		t.Fatalf("references before: %v, want %v", before, want)
	}
	out := filepath.Join(t.TempDir(), "out.xlsx")
	got, err := Run(in, ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:Old Name"), Name: "New"}), Options{Out: out})
	if err != nil {
		t.Fatal(err)
	}
	written, err := os.ReadFile(out) //nolint:gosec // test output
	if err != nil {
		t.Fatal(err)
	}
	checkUntouched(t, data, written, got.Parts)
	after, _, err := staleRefs(written, "Old Name")
	if err != nil {
		t.Fatal(err)
	}
	if len(after) != 0 {
		t.Errorf("references after: %v", after)
	}
	if now, _, err := staleRefs(written, "New"); err != nil || !maps.Equal(now, want) {
		t.Errorf("references to the new name: %v, %v", now, err)
	}
}

// renameEndToEndBook is TestRenameRefsEndToEnd's workbook: sheet Other
// reads sheet "Old Name" from a cell formula, a table column formula and
// three x14 extension formulas (a conditional format, a data validation,
// a sparkline).
func renameEndToEndBook() xlsxtest.Book {
	const x14 = `xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"`
	const xm = `xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"`
	return xlsxtest.Book{Sheets: []xlsxtest.Sheet{
		{Name: "Old Name", Rows: `<row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c></row>`, Dimension: "A1:B1"},
		{Name: "Other", Rows: `<row r="1"><c r="A1" t="str"><v>A</v></c></row><row r="2"><c r="A2"><f>'Old Name'!A1*2</f><v>2</v></c></row>`, Dimension: "A1:A2",
			Tables: []string{`<table id="1" name="T1" displayName="T1" ref="A1:A2"><autoFilter ref="A1:A2"/><tableColumns count="1">` +
				`<tableColumn id="1" name="A"><calculatedColumnFormula>'Old Name'!A1*2</calculatedColumnFormula></tableColumn></tableColumns>` +
				`<tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`},
			End: `<extLst>` +
				`<ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}" ` + x14 + `><x14:conditionalFormattings><x14:conditionalFormatting ` + xm + `>` +
				`<x14:cfRule type="expression" priority="1" id="{00000000-0000-0000-0000-000000000001}"><xm:f>'Old Name'!$A$1&gt;0</xm:f><x14:dxf/></x14:cfRule>` +
				`<xm:sqref>B1:B3</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext>` +
				`<ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}" ` + x14 + `><x14:dataValidations count="1" ` + xm + `>` +
				`<x14:dataValidation type="list" allowBlank="1"><x14:formula1><xm:f>'Old Name'!$A$1:$B$1</xm:f></x14:formula1><xm:sqref>C1</xm:sqref></x14:dataValidation></x14:dataValidations></ext>` +
				`<ext uri="{05C60535-1F16-4fd2-B633-F4F36F0B64E0}" ` + x14 + `><x14:sparklineGroups ` + xm + `><x14:sparklineGroup><x14:colorSeries rgb="FF376092"/><x14:sparklines>` +
				`<x14:sparkline><xm:f>'Old Name'!A1:B1</xm:f><xm:sqref>D1</xm:sqref></x14:sparkline></x14:sparklines></x14:sparklineGroup></x14:sparklineGroups></ext></extLst>`},
	}}
}
