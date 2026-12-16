package apply

import (
	"bytes"
	"errors"
	"maps"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// The sheet.duplicate laws. laws.Suite models an operation that sets a
// value of a target inside one part; a copy adds parts and changes the
// workbook, its relationships and the content types, which the suite's
// untargeted law (every other part byte for byte, the part count
// equal) cannot express, and a copy has no identity write. So the five
// laws are written here with the harness's helpers (laws.Private,
// laws.Parts, laws.SameParts):
//
//   - identity: a copy and the delete of the copy (its alias) in one
//     plan write nothing, on a workbook without formulas (with
//     formulas the calculation chain goes, as sheet.delete documents);
//   - read after write: the copy reads as its source (cells, merges,
//     hyperlinks, validations, conditional formats, filter, hidden
//     rows and columns), with the source's sheet-scoped names;
//   - untargeted: every part but the workbook, its relationships, the
//     content types and the calculation chain is byte for byte the
//     input's, the source sheet's included; the added parts are the
//     copy, its relationships and its printer settings; in the workbook
//     only sheets, definedNames, bookViews and calcPr change;
//   - atomicity: a plan failing after the copy, and a fault at each
//     save stage, leave the file as it was;
//   - sequencing: [copy a, copy b] equals [copy a] then [copy b].

// dupLawBook is the laws' workbook: dupBook's sheets (a selected sheet
// with a formula, a filter, merges, cols, a URL hyperlink and printer
// settings, sheet-scoped names) without a calculation chain.
func dupLawBook() xlsxtest.Book {
	return xlsxtest.Book{
		DefinedNames: `<definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Budget!$A$1:$B$2</definedName>` +
			`<definedName name="_xlnm.Print_Area" localSheetId="0">Budget!$A$1:$C$9</definedName>` +
			`<definedName name="Mine" localSheetId="1">Other!$A$1</definedName>`,
		ActiveTab: 1,
		Sheets: []xlsxtest.Sheet{
			{
				Name:  "Budget",
				Views: `<sheetViews><sheetView workbookViewId="0"/></sheetViews>`,
				Head:  `<cols><col min="1" max="1" width="20" customWidth="1"/></cols>`,
				Rows:  `<row r="1"><c r="A1"><v>1</v></c><c r="B1" t="inlineStr"><is><t>x</t></is></c></row><row r="2" hidden="1"><c r="A2"><v>2</v></c></row>`,
				Tail: `<autoFilter ref="A1:B2"/><mergeCells count="1"><mergeCell ref="C1:D1"/></mergeCells>` +
					`<conditionalFormatting sqref="A1:A2"><cfRule type="expression" priority="1"><formula>A1&gt;1</formula></cfRule></conditionalFormatting>` +
					`<dataValidations count="1"><dataValidation type="whole" sqref="A1:A2"><formula1>0</formula1><formula2>9</formula2></dataValidation></dataValidations>` +
					`<hyperlinks><hyperlink ref="A1" r:id="rIdL"/><hyperlink ref="B1" location="Other!A1"/></hyperlinks>`,
				End: `<pageSetup orientation="landscape" r:id="rIdP"/>`,
				Rels: []string{
					`<Relationship Id="rIdL" Type="` + ctypes.RelHyperlink + `" Target="https://example.com/" TargetMode="External"/>`,
					`<Relationship Id="rIdP" Type="` + ctypes.RelPrinterSettings + `" Target="../printerSettings/printerSettings1.bin"/>`,
				},
			},
			{Name: "Other", Views: `<sheetViews><sheetView tabSelected="1" workbookViewId="0"/></sheetViews>`, Rows: `<row r="1"><c r="A1"><v>5</v></c></row>`},
		},
		Parts: []xlsxtest.Part{{Name: "xl/printerSettings/printerSettings1.bin", ContentType: ctypes.CTSpreadsheetmlPrinterSettings, Body: "\x00printer\x01"}},
	}
}

// writeBook writes b into a new temporary directory.
func writeBook(t *testing.T, b xlsxtest.Book) string {
	t.Helper()
	p, err := b.Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// dupPlan is a plan copying sheet at as name (alias as when set), with
// more ops after it.
func dupPlan(at, name, as string, more ...ops.Spec) *ops.Plan {
	d := &ops.SheetDuplicate{At: ops.AtSheet(model.SheetID(at)), Name: name}
	if as != "" {
		d.As = ops.Ptr(as)
	}
	return ops.NewPlan(append([]ops.Spec{d}, more...)...)
}

// fileState is a file's bytes and modification time.
type fileState struct {
	data []byte
	mod  int64
}

// stateOf reads path's state.
func stateOf(t *testing.T, path string) fileState {
	t.Helper()
	data, err := os.ReadFile(path) //nolint:gosec // test file
	if err != nil {
		t.Fatal(err)
	}
	fi, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	return fileState{data, fi.ModTime().UnixNano()}
}

// same fails t unless path still has state s, alone in its directory.
func (s fileState) same(t *testing.T, path, what string) {
	t.Helper()
	now := stateOf(t, path)
	if !bytes.Equal(now.data, s.data) || now.mod != s.mod {
		t.Errorf("%s: the file changed", what)
	}
	if entries, err := os.ReadDir(filepath.Dir(path)); err != nil || len(entries) != 1 {
		t.Errorf("%s: the directory holds %d entries (%v)", what, len(entries), err)
	}
}

// sheetLook is what read shows of sheet name of data, with the
// sheet's own prefix taken off the addresses of what it holds (merges,
// hidden runs, the at of hyperlinks, validations, conditional formats,
// the filter and notes, the cells a note's reason names, and a spill
// member's anchor) so that a copy and its source compare: the cells
// (formulas as stored), merges, hyperlinks, validations, conditional
// formats, filter, hidden rows and columns, and notes. Formulas and
// hyperlink locations keep every sheet name: a copy keeps them as
// they are.
func sheetLook(t *testing.T, data []byte, name string) string {
	t.Helper()
	c, err := read.Cells(data, read.CellsRequest{Sheet: model.SheetID(name)}, read.Options{})
	if err != nil {
		return "error: " + err.Error()
	}
	prefix := formula.SheetPrefix(name, "")
	local := func(a *string) { *a = "SHEET!" + strings.TrimPrefix(*a, prefix) }
	for _, list := range [][]string{c.Merges, c.Hidden} {
		for i := range list {
			local(&list[i])
		}
	}
	for i := range c.Hyperlinks {
		local(&c.Hyperlinks[i].At)
	}
	for i := range c.Validations {
		local(&c.Validations[i].At)
	}
	for i := range c.ConditionalFormats {
		local(&c.ConditionalFormats[i].At)
	}
	if c.AutoFilter != nil {
		local(&c.AutoFilter.At)
	}
	for i := range c.Notes {
		local(&c.Notes[i].At)
		c.Notes[i].Reason = strings.ReplaceAll(c.Notes[i].Reason, " "+prefix, " SHEET!")
	}
	b, err := cli.Marshal(struct {
		Cells       *read.CellMap          `json:"cells"`
		Merges      []string               `json:"merges"`
		Hyperlinks  []read.HyperlinkEntry  `json:"hyperlinks"`
		Validations []read.ValidationEntry `json:"validations"`
		CondFormats []read.CondFormatEntry `json:"conditional_formats"`
		AutoFilter  *read.AutoFilterEntry  `json:"auto_filter"`
		Hidden      []string               `json:"hidden"`
		Notes       []model.Note           `json:"notes"`
	}{c.Cells, c.Merges, c.Hyperlinks, c.Validations, c.ConditionalFormats, c.AutoFilter, c.Hidden, c.Notes})
	if err != nil {
		t.Fatal(err)
	}
	// A spill or array member names its anchor sheet-qualified.
	quoted, err := cli.Marshal(prefix)
	if err != nil {
		t.Fatal(err)
	}
	return strings.ReplaceAll(string(b), `"spill":`+strings.TrimSuffix(string(quoted), `"`), `"spill":"SHEET!`)
}

// scopedNames returns the refers_to of the names scoped to sheet, by
// name, with the sheet's prefix replaced as sheetLook does.
func scopedNames(t *testing.T, data []byte, sheet string) map[string]string {
	t.Helper()
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	out := map[string]string{}
	for _, n := range wb.Names {
		if n.Scope == model.SheetID(sheet) {
			out[n.Name] = strings.ReplaceAll(n.RefersTo, formula.SheetPrefix(sheet, ""), "SHEET!")
		}
	}
	return out
}

// workbookRest is the workbook part's (wb's) root content without the
// elements sheet.duplicate may change (sheets, definedNames,
// bookViews, calcPr), each child's bytes in order.
func workbookRest(t *testing.T, wb []byte) string {
	t.Helper()
	doc, err := tree.Parse(wb)
	if err != nil {
		t.Fatal(err)
	}
	var b strings.Builder
	for e := range doc.Root().ElementsSeq() {
		switch e.Local() {
		case "sheets", "definedNames", "bookViews", "calcPr":
			continue
		}
		b.Write(e.Raw())
	}
	return b.String()
}

// TestLawsSheetDuplicate runs the five laws on the law workbook, for a
// copy of each sheet.
func TestLawsSheetDuplicate(t *testing.T) {
	xlsxtest.Skip(t, func() {
		src := writeBook(t, dupLawBook())
		for _, sh := range []string{"Budget", "Other"} {
			// Identity: a copy deleted in the same plan writes nothing.
			path := laws.Private(t, src)
			before := stateOf(t, path)
			res, err := Run(path, dupPlan(sh, "Copy", "c", &ops.SheetDelete{At: ops.AtSheet("$c")}), Options{})
			if err != nil {
				t.Fatalf("%s: copy and delete: %v", sh, err)
			}
			if res.Saved != "" {
				t.Errorf("%s: copy and delete saved %s", sh, res.Saved)
			}
			before.same(t, path, sh+": copy and delete")

			// Read after write and untargeted.
			out := filepath.Join(t.TempDir(), "out.xlsx")
			res, err = Run(src, dupPlan(sh, "Copy", ""), Options{Out: out})
			if err != nil {
				t.Fatalf("%s: %v", sh, err)
			}
			in, written := stateOf(t, src).data, stateOf(t, out).data
			if got, want := sheetLook(t, written, "Copy"), sheetLook(t, in, sh); got != want {
				t.Errorf("%s: the copy reads\n%s\nthe source\n%s", sh, got, want)
			}
			if got, want := sheetLook(t, written, sh), sheetLook(t, in, sh); got != want {
				t.Errorf("%s: the source now reads\n%s\nwas\n%s", sh, got, want)
			}
			if got, want := scopedNames(t, written, "Copy"), scopedNames(t, in, sh); len(want) == 0 || !mapsEqual(got, want) {
				t.Errorf("%s: the copy's names %v, the source's %v", sh, got, want)
			}
			checkDuplicateParts(t, in, written, res.Parts)

			// Atomicity: a failing op after the copy, and each save stage.
			path = laws.Private(t, src)
			before = stateOf(t, path)
			if _, err := Run(path, dupPlan(sh, "Copy", "", &ops.SheetDelete{At: ops.AtSheet("sheet:dd no such sheet")}), Options{}); err == nil {
				t.Errorf("%s: a plan failing after the copy succeeded", sh)
			}
			before.same(t, path, sh+": failing plan")
			for _, stage := range []string{opc.StageCreate, opc.StageWrite, opc.StageChmod, opc.StageSync, opc.StageClose, opc.StageRename} {
				path := laws.Private(t, src)
				before := stateOf(t, path)
				restore := opc.SetFaultHookFor(path, func(st, _ string) error {
					if st == stage {
						return errors.New("injected at " + st)
					}
					return nil
				})
				_, err := Run(path, dupPlan(sh, "Copy", ""), Options{})
				restore()
				if err == nil {
					t.Errorf("%s: commit succeeded with a fault at %s", sh, stage)
				}
				before.same(t, path, sh+": fault at "+stage)
			}
		}

		// Sequencing: [a, b] and [a] then [b].
		dir := t.TempDir()
		one, two := filepath.Join(dir, "one.xlsx"), filepath.Join(dir, "two.xlsx")
		a := &ops.SheetDuplicate{At: ops.AtSheet("sheet:Budget"), Name: "A"}
		b := &ops.SheetDuplicate{At: ops.AtSheet("sheet:A"), Name: "B", To: ops.Ptr(ops.AtSheet("sheet:Budget")), Position: ops.Ptr(ops.Before)}
		if _, err := Run(src, ops.NewPlan(a, b), Options{Out: one}); err != nil {
			t.Fatal(err)
		}
		if _, err := Run(src, ops.NewPlan(a), Options{Out: two}); err != nil {
			t.Fatal(err)
		}
		if _, err := Run(two, ops.NewPlan(b), Options{}); err != nil {
			t.Fatal(err)
		}
		if err := laws.SameParts(one, two, ""); err != nil {
			t.Errorf("sequencing: [a, b] and [a] then [b]: %v", err)
		}
	})
}

// mapsEqual reports whether two string maps are equal.
func mapsEqual(a, b map[string]string) bool {
	if len(a) != len(b) {
		return false
	}
	for k, v := range a {
		if w, ok := b[k]; !ok || w != v {
			return false
		}
	}
	return true
}

// workbookPartOf returns the workbook part's name of the package data.
func workbookPartOf(t *testing.T, data []byte) string {
	t.Helper()
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	w, err := edit.New(pkg)
	if err != nil {
		t.Fatal(err)
	}
	return w.WorkbookPart()
}

// checkDuplicateParts: a copy's output (written, from in) keeps every
// input part but the content types, the workbook, its relationships and
// a calculation chain byte for byte, lists the parts it
// changed (changed), adds only a worksheet beside the workbook part
// (worksheets/ in its folder), its relationships and
// printer settings, and changes in the workbook part only the elements
// workbookRest leaves out.
func checkDuplicateParts(t *testing.T, in, written []byte, changed []string) {
	t.Helper()
	pa, err := xlsxtest.Parts(in)
	if err != nil {
		t.Fatal(err)
	}
	pb, err := xlsxtest.Parts(written)
	if err != nil {
		t.Fatal(err)
	}
	slashed := func(m map[string][]byte) map[string][]byte {
		out := map[string][]byte{}
		for k, v := range m {
			out["/"+strings.TrimPrefix(k, "/")] = v
		}
		return out
	}
	pa, pb = slashed(pa), slashed(pb)
	wbPart := workbookPartOf(t, in)
	changeable := []string{"/[Content_Types].xml", wbPart, opc.RelsName(wbPart)}
	for name, data := range pa {
		y, ok := pb[name]
		switch {
		case slices.Contains(changeable, name) || strings.EqualFold(path.Base(name), "calcChain.xml"):
			if ok && !bytes.Equal(y, data) && !slices.Contains(changed, name) {
				t.Errorf("%s changed but is not listed", name)
			}
		case !ok:
			t.Errorf("%s is gone", name)
		case !bytes.Equal(y, data):
			t.Errorf("%s changed", name)
		}
	}
	for name := range pb {
		if _, ok := pa[name]; ok {
			continue
		}
		if !slices.Contains(changed, name) {
			t.Errorf("added %s is not listed", name)
		}
		if !strings.HasPrefix(name, path.Join(path.Dir(wbPart), "worksheets")+"/") && !strings.Contains(name, "/printerSettings") {
			t.Errorf("added %s", name)
		}
	}
	if workbookRest(t, pa[wbPart]) != workbookRest(t, pb[wbPart]) {
		t.Error("the workbook changed outside sheets, definedNames, bookViews and calcPr")
	}
}

// TestScalingSheetDuplicate: sheet.duplicate is linear in the sheet
// (units of 25 rows of 10 cells, with a merge and a hyperlink per
// unit).
func TestScalingSheetDuplicate(t *testing.T) {
	xlsxtest.Skip(t, func() {
		laws.Scales(t, "xlsx apply sheet.duplicate", func(n int) (func() error, error) {
			in := linkBook(t, n*25)
			p := dupPlan("Budget", "Copy", "")
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
	})
}

// TestSheetDuplicateRecalc: a copy holding formulas drops the
// calculation chain (its cells are not in it) and asks for no
// recalculation; a copy without formulas keeps it; a copy landing
// inside a 3-D span reports stale-values.
func TestSheetDuplicateRecalc(t *testing.T) {
	xlsxtest.Skip(t, func() {
		src := writeBook(t, v2Book())
		stale := func(r *Result) bool {
			return slices.ContainsFunc(r.Hazards, func(h plan.Hazard) bool { return h.Kind == "stale-values" })
		}
		r, err := Run(src, dupPlan("Budget", "Copy", ""), Options{DryRun: true})
		if err != nil {
			t.Fatal(err)
		}
		if !slices.Contains(r.Parts, "/xl/calcChain.xml") || stale(r) {
			t.Errorf("copy with formulas: parts %v, hazards %+v", r.Parts, r.Hazards)
		}
		r, err = Run(src, dupPlan("Other", "Copy", "", &ops.CellSet{At: ops.AtCell("Copy!A1"), Value: ops.Num(1)}), Options{DryRun: true})
		if err != nil {
			t.Fatal(err)
		}
		if !slices.Contains(r.Parts, "/xl/calcChain.xml") {
			t.Errorf("copy of a sheet with formulas kept the chain: %v", r.Parts)
		}
		plain := v2Book()
		plain.Sheets[1].Rows = `<row r="1"><c r="B1"><v>5</v></c></row>`
		r, err = Run(writeBook(t, plain), dupPlan("Other", "Copy", ""), Options{DryRun: true})
		if err != nil {
			t.Fatal(err)
		}
		if slices.Contains(r.Parts, "/xl/calcChain.xml") || stale(r) {
			t.Errorf("copy without formulas: parts %v, hazards %+v", r.Parts, r.Hazards)
		}
		span := v2Book()
		span.Sheets = append(span.Sheets, xlsxtest.Sheet{Name: "Sum", Rows: `<row r="1"><c r="A1"><f>SUM(Budget:Other!B1)</f><v>5</v></c></row>`})
		r, err = Run(writeBook(t, span), dupPlan("Budget", "Copy", ""), Options{DryRun: true})
		if err != nil {
			t.Fatal(err)
		}
		if !stale(r) {
			t.Errorf("a copy inside Budget:Other: hazards %+v", r.Hazards)
		}
	})
}

// TestSheetAddLocalRelNamespace: a workbook that declares the
// relationships namespace on each <sheet> entry rather than above them
// (some generators do; calamine's date_quoted_format.xlsx) takes a new
// sheet from sheet.add and sheet.duplicate, the declaration written on
// the new entry, and reads back.
func TestSheetAddLocalRelNamespace(t *testing.T) {
	xlsxtest.Skip(t, func() {
		decl := ` xmlns:r="` + xlsxtest.NSRel + `"`
		src := rezip(t, xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Budget", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`}}}, "xl/workbook.xml", func(body string) string {
			body = strings.Replace(body, decl, "", 1)
			body = strings.Replace(body, `<sheet name="Budget"`, `<sheet`+decl+` name="Budget"`, 1)
			if strings.Count(body, decl) != 1 {
				t.Fatalf("workbook: %s", body)
			}
			return body
		})
		for _, p := range []*ops.Plan{ops.NewPlan(&ops.SheetAdd{Name: "New"}), dupPlan("Budget", "New", "")} {
			out := filepath.Join(t.TempDir(), "out.xlsx")
			if _, err := Run(src, p, Options{Out: out}); err != nil {
				t.Fatalf("%v", err)
			}
			wb, err := read.Workbook(stateOf(t, out).data, read.Options{})
			if err != nil || len(wb.Sheets) != 2 || wb.Sheets[1].Name != "New" {
				t.Errorf("read back %+v, %v", wb, err)
			}
		}
	})
}

// rezip writes book b with its part name (zip name, no leading slash)
// passed through change, and returns the file's path: a fixture whose
// markup xlsxtest does not write.
func rezip(t *testing.T, b xlsxtest.Book, name string, change func(string) string) string {
	t.Helper()
	data, err := b.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	parts, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	if _, ok := parts[name]; !ok {
		t.Fatalf("no part %s", name)
	}
	var members []opc.ZipMember
	for _, n := range slices.Sorted(maps.Keys(parts)) {
		body := string(parts[n])
		if n == name {
			body = change(body)
		}
		members = append(members, opc.ZipMember{Name: n, Body: body})
	}
	zipped, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	src := filepath.Join(t.TempDir(), "in.xlsx")
	if err := os.WriteFile(src, zipped, 0o600); err != nil {
		t.Fatal(err)
	}
	return src
}

// guidSheet is a worksheet with Excel's per-object GUIDs: xr:uid on the
// root, the autoFilter, a data validation and a hyperlink (sharing the
// root's GUID), and a data bar whose main rule names its x14:cfRule
// twin by x14:id (in another case); the ext uris and the
// customSheetView guid are not per-object.
const (
	guidRoot = `xmlns:xr="http://schemas.microsoft.com/office/spreadsheetml/2014/revision" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main" xr:uid="{0A1B2C3D-0000-4000-8000-000000000001}" `
	guidTail = `<autoFilter ref="A1:A2" xr:uid="{0A1B2C3D-0000-4000-8000-000000000002}"/>` +
		`<conditionalFormatting sqref="A1:A2"><cfRule type="dataBar" priority="1"><dataBar><cfvo type="min"/><cfvo type="max"/><color rgb="FF638EC6"/></dataBar>` +
		`<extLst><ext uri="{B025F937-C7B1-47D3-B67F-A62EFF666E3E}"><x14:id>{0A1B2C3D-0000-4000-8000-000000000003}</x14:id></ext></extLst></cfRule></conditionalFormatting>` +
		`<dataValidations count="1"><dataValidation type="whole" sqref="A1:A2" xr:uid="{0A1B2C3D-0000-4000-8000-000000000004}"><formula1>0</formula1><formula2>9</formula2></dataValidation></dataValidations>` +
		`<hyperlinks><hyperlink ref="A1" location="Budget!A2" xr:uid="{0A1B2C3D-0000-4000-8000-000000000001}"/></hyperlinks>`
	guidEnd = `<extLst><ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}"><x14:conditionalFormattings><x14:conditionalFormatting xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">` +
		`<x14:cfRule type="dataBar" id="{0a1b2c3d-0000-4000-8000-000000000003}"><x14:dataBar minLength="0" maxLength="100"><x14:cfvo type="autoMin"/><x14:cfvo type="autoMax"/></x14:dataBar></x14:cfRule>` +
		`<xm:sqref>A1:A2</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext></extLst>`
)

// TestSheetDuplicateGUIDs: the copy carries none of its source's
// per-object GUIDs; its fresh ones come from the transaction's id
// source (the same seed writes the same bytes, another seed other
// GUIDs), one per source GUID, so the data bar's x14:id still names its
// x14:cfRule and the hyperlink shares the root's; the ext uris stay;
// the gate passes and the source is untouched.
func TestSheetDuplicateGUIDs(t *testing.T) {
	xlsxtest.Skip(t, func() {
		book := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Budget", Rows: `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><v>2</v></c></row>`, Tail: guidTail, End: guidEnd}}}
		src := rezip(t, book, "xl/worksheets/sheet1.xml", func(body string) string {
			out := strings.Replace(body, "<worksheet ", "<worksheet "+guidRoot, 1)
			if out == body {
				t.Fatalf("sheet: %s", body)
			}
			return out
		})
		clock := time.Date(2026, 1, 1, 0, 0, 0, 0, time.UTC)
		run := func(seed int64) (string, []byte) {
			out := filepath.Join(t.TempDir(), "out.xlsx")
			if _, err := Run(src, dupPlan("Budget", "Copy", ""), Options{Out: out, IDs: ids.Fixed(seed, clock)}); err != nil {
				t.Fatalf("seed %d: %v", seed, err)
			}
			data := stateOf(t, out).data
			text, ok := sheetPart(data, "Copy")
			if !ok {
				t.Fatal("no copy")
			}
			return text, data
		}
		copied, first := run(1)
		_, again := run(1)
		other, _ := run(2)
		if !bytes.Equal(first, again) {
			t.Error("the same seed wrote different bytes")
		}
		source, ok := sheetPart(stateOf(t, src).data, "Budget")
		if !ok {
			t.Fatal("no source")
		}
		if after, _ := sheetPart(first, "Budget"); after != source {
			t.Error("the source sheet changed")
		}
		was, now, then := objectGUIDs(source), objectGUIDs(copied), objectGUIDs(other)
		if len(was) != 4 || len(now) != 4 || len(then) != 4 {
			t.Fatalf("GUIDs: source %v, copy %v, other seed %v", was, now, then)
		}
		for g := range now {
			if was[g] || then[g] {
				t.Errorf("GUID %s is the source's or another seed's", g)
			}
		}
		for _, keep := range []string{`ext uri="{B025F937-C7B1-47D3-B67F-A62EFF666E3E}"`, `ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}"`} {
			if !strings.Contains(copied, keep) {
				t.Errorf("the copy lost %s", keep)
			}
		}
		// The pairs: the x14:id and the x14:cfRule id; the root and the
		// hyperlink.
		pair := func(re string) []string {
			var got []string
			for _, m := range regexp.MustCompile(re).FindAllStringSubmatch(copied, -1) {
				got = append(got, strings.ToUpper(m[1]))
			}
			return got
		}
		if a, b := pair(`<x14:id>\{([^}]+)\}`), pair(`<x14:cfRule [^>]*id="\{([^}]+)\}"`); len(a) != 1 || len(b) != 1 || a[0] != b[0] {
			t.Errorf("x14:id %v, x14:cfRule %v", a, b)
		}
		if a, b := pair(`<worksheet [^>]*xr:uid="\{([^}]+)\}"`), pair(`<hyperlink [^>]*xr:uid="\{([^}]+)\}"`); len(a) != 1 || len(b) != 1 || a[0] != b[0] {
			t.Errorf("worksheet %v, hyperlink %v", a, b)
		}
	})
}

// namesBook is a two-sheet book whose first sheet, Budget, holds n
// sheet-scoped defined names (each naming a cell of the sheet).
func namesBook(t *testing.T, n int) string {
	t.Helper()
	var names strings.Builder
	for i := 1; i <= n; i++ {
		k := strconv.Itoa(i)
		names.WriteString(`<definedName name="Name_` + k + `" localSheetId="0">Budget!$A$` + k + `</definedName>`)
	}
	return writeBook(t, xlsxtest.Book{SST: []string{"<t>x</t>"}, DefinedNames: names.String(), Sheets: []xlsxtest.Sheet{
		{Name: "Budget", Rows: xlsxtest.Grid(2, 2)},
		{Name: "Other", Rows: xlsxtest.Grid(1, 1)},
	}})
}

// TestScalingSheetDuplicateNames: sheet.duplicate copying a sheet's
// scoped defined names, and reporting each copy as changed, is linear
// in the names (one unit is one name), not a rescan of every name per
// copied name: in bytes and allocations (Scales), and in time
// (TimeScales) for the alloc-free scans.
func TestScalingSheetDuplicateNames(t *testing.T) {
	xlsxtest.Skip(t, func() {
		setup := func(n int) (func() error, error) {
			in := namesBook(t, n)
			p := dupPlan("Budget", "Copy", "")
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		}
		laws.Scales(t, "xlsx apply sheet.duplicate, many sheet-scoped names", setup)
		laws.TimeScales(t, "xlsx apply sheet.duplicate, many sheet-scoped names", setup)
	})
}
