package apply

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Differential formats a plan makes (rulings A5, C3): a dxfs entry the
// plan appended that nothing names at the end of the plan is removed
// again, with the list's count, so a conditional format set and
// deleted writes nothing (R2); and a dxfs list holding an
// mc:AlternateContent counts its Fallback's entries, as cellXfs does
// (sml.Entries).

// The dxfs a plan below appends: no entry of cfDxfs is either.
var (
	madeDxfA = &ops.CondDxf{Bold: ops.Ptr(true), Fill: ops.Ptr("123457")}
	madeDxfB = &ops.CondDxf{Italic: ops.Ptr(true), Color: ops.Ptr("654321")}
)

// The read forms of madeDxfA and madeDxfB.
const (
	madeDxfAShown = `"dxf":{"bold":true,"fill":"123457"}`
	madeDxfBShown = `"dxf":{"italic":true,"color":"654321"}`
)

// setCF is range.set_conditional_format of one cell_is rule on at with
// dxf d.
func setCF(at string, d *ops.CondDxf) ops.Spec {
	return &ops.RangeSetConditionalFormat{At: ops.AtSqref(at), Rules: []ops.CondRule{
		{Type: "cell_is", Operator: ops.Ptr("greater_than"), Formulas: []string{"=100"}, Dxf: d}}}
}

// deleteCF is range.delete_conditional_format of at.
func deleteCF(at string) ops.Spec {
	return &ops.RangeDeleteConditionalFormat{At: ops.AtSqref(at)}
}

// dxfsOf returns the output's dxfs count attribute ("-" when it has
// none, "" when there is no dxfs element) and its dxf elements.
func dxfsOf(t *testing.T, data []byte) (string, []string) {
	t.Helper()
	parts, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	s := string(parts["xl/styles.xml"])
	m := regexp.MustCompile(`(?s)<(?:\w+:)?dxfs\b([^>]*?)(/>|>(.*?)</(?:\w+:)?dxfs>)`).FindStringSubmatch(s)
	if m == nil {
		return "", nil
	}
	count := "-"
	if c := regexp.MustCompile(`count="(\d+)"`).FindStringSubmatch(m[1]); c != nil {
		count = c[1]
	}
	return count, regexp.MustCompile(`(?s)<(?:\w+:)?dxf\b(?:[^>]*/>|.*?</(?:\w+:)?dxf>)`).FindAllString(m[3], -1)
}

// runPlan runs specs on in, writing out, and returns the result and the
// bytes written (the input's when nothing was written).
func runPlan(t *testing.T, in string, specs ...ops.Spec) (*Result, []byte) {
	t.Helper()
	out := filepath.Join(t.TempDir(), "out.xlsx")
	res, err := Run(in, ops.NewPlan(specs...), Options{Out: out})
	if err != nil {
		t.Fatalf("plan: %v", err)
	}
	path := out
	if res.Saved == "" {
		path = in
	}
	data, err := os.ReadFile(path) //nolint:gosec // test output
	if err != nil {
		t.Fatal(err)
	}
	return res, data
}

// wantNoOp fails unless res is a plan that wrote nothing: parts [],
// nothing saved, new_base the base.
func wantNoOp(t *testing.T, label string, res *Result) {
	t.Helper()
	if len(res.Parts) != 0 || res.Saved != "" || res.NewBase != res.Base {
		t.Errorf("%s: parts %v, saved %q, new_base == base %v; want a no-op", label, res.Parts, res.Saved, res.NewBase == res.Base)
	}
}

// TestCondFormatSetDeleteNoOp (rulings A5, R2): a conditional format
// set with a new dxf and deleted again in the same plan writes nothing,
// on a workbook whose dxfs holds entries, one whose dxfs is empty
// (<dxfs count="0"/>), one whose styles part has no dxfs, one without
// a styles part (the part the set added goes, with its relationship
// and content type; in these two its rules name no dxfs entry: with a
// rule naming one, the append is refused, ruling C13,
// TestDxfAppendDangling), one whose dxfs tag has single quotes and spaces and one whose
// dxfs has no count (the input's own bytes come back), and when the
// set is first replaced by a second set with another new dxf; and on a
// sheet whose conditional formats are apart (whitespace between them),
// the sheet too. A set
// whose dxf the list already holds appends nothing and is a no-op too.
// Before, the appended dxf (and the count) stayed: parts listed the
// styles part.
func TestCondFormatSetDeleteNoOp(t *testing.T) {
	xlsxtest.Skip(t, func() {
		noDxfs := cfBook()
		noDxfs.Dxfs = nil
		withoutList := brokenStylesBook(`<styleSheet xmlns="` + xlsxtest.NSMain + `"><fonts count="1"><font/></fonts><fills count="1"><fill/></fills>` +
			`<borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="1"><xf xfId="0"/></cellXfs></styleSheet>`)
		noPart := cfBook()
		noPart.NoStyles = true
		noDxfs, noPart = withoutDxfIDs(noDxfs), withoutDxfIDs(noPart)
		quoted := brokenStylesBook(`<styleSheet xmlns="` + xlsxtest.NSMain + `"><fonts count="1"><font/></fonts><fills count="1"><fill/></fills>` +
			`<borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="1"><xf xfId="0"/></cellXfs>` +
			`<dxfs  count='1' >` + cfDxfs[0] + `</dxfs></styleSheet>`)
		uncounted := brokenStylesBook(strings.Replace(quoted.Parts[0].Body, `<dxfs  count='1' >`, `<dxfs>`, 1))
		for label, book := range map[string]xlsxtest.Book{"dxfs of three": cfBook(), "empty dxfs": noDxfs, "no dxfs": withoutList, "no styles part": noPart,
			"dxfs tag as stored": quoted, "dxfs without count": uncounted} {
			sh := book.Sheets[0].Name
			in, _ := hlWrite(t, book)
			res, _ := runPlan(t, in, setCF(sh+"!J1:J5", madeDxfA), deleteCF(sh+"!J1:J5"))
			wantNoOp(t, label+": set then delete", res)
			res, _ = runPlan(t, in, setCF(sh+"!J1:J5", madeDxfA), setCF(sh+"!J1:J5", madeDxfB), deleteCF(sh+"!J1:J5"))
			wantNoOp(t, label+": set, set again, delete", res)
		}
		in, _ := hlWrite(t, cfBook())
		res, _ := runPlan(t, in, setCF("Budget!J1:J5", &ops.CondDxf{Color: ops.Ptr("9C0006"), Fill: ops.Ptr("FFC7CE")}), deleteCF("Budget!J1:J5"))
		wantNoOp(t, "a dxf the list holds", res)
		// Conditional formats separated by whitespace, as ClosedXML's
		// Extra_formulas_CellIs_type.xlsx stores them: the element run
		// the set and the delete rewrote is the input's again, so the
		// sheet keeps its own bytes.
		spaced := cfBook()
		spaced.Sheets[0].Tail = strings.ReplaceAll(spaced.Sheets[0].Tail, "</conditionalFormatting><conditionalFormatting", "</conditionalFormatting>\n\t<conditionalFormatting")
		in, _ = hlWrite(t, spaced)
		res, _ = runPlan(t, in, setCF("Budget!J1:J5", madeDxfA), deleteCF("Budget!J1:J5"))
		wantNoOp(t, "conditional formats apart", res)
	})
}

// TestCondFormatMadeDxfKept (rulings A5): only trailing entries the
// plan made that nothing names at the end go, so no dxfId shifts. Rows,
// on cfBook (three dxfs): set J (A), set K (B), delete K: B goes, count
// 4, J reads A; set J (A), set K (B), delete J: A is not trailing and
// stays with B, count 5, K reads B; set J (A), sheet.duplicate, delete
// J: the copy's rule names A, so it stays, count 4, the copy reads A.
func TestCondFormatMadeDxfKept(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, cfBook())
		_, data := runPlan(t, in, setCF("Budget!J1:J5", madeDxfA), setCF("Budget!K1:K5", madeDxfB), deleteCF("Budget!K1:K5"))
		if count, list := dxfsOf(t, data); count != "4" || len(list) != 4 {
			t.Errorf("delete K: dxfs count %s, %d entries; want 4 and 4", count, len(list))
		}
		if got := condFormatsOf(t, data, "Budget!J1:K5"); !strings.Contains(got, madeDxfAShown) || strings.Contains(got, "K1:K5") {
			t.Errorf("delete K: %s, want J with A alone", got)
		}
		_, data = runPlan(t, in, setCF("Budget!J1:J5", madeDxfA), setCF("Budget!K1:K5", madeDxfB), deleteCF("Budget!J1:J5"))
		if count, list := dxfsOf(t, data); count != "5" || len(list) != 5 {
			t.Errorf("delete J: dxfs count %s, %d entries; want 5 and 5", count, len(list))
		}
		if got := condFormatsOf(t, data, "Budget!J1:K5"); !strings.Contains(got, madeDxfBShown) || strings.Contains(got, "J1:J5") {
			t.Errorf("delete J: %s, want K with B alone", got)
		}
		_, data = runPlan(t, in, setCF("Budget!J1:J5", madeDxfA),
			&ops.SheetDuplicate{At: ops.AtSheet("sheet:Budget"), Name: "Copy"}, deleteCF("Budget!J1:J5"))
		if count, list := dxfsOf(t, data); count != "4" || len(list) != 4 {
			t.Errorf("duplicate: dxfs count %s, %d entries; want 4 and 4", count, len(list))
		}
		if got := condFormatsOf(t, data, "Copy!J1:J5"); !strings.Contains(got, madeDxfAShown) {
			t.Errorf("duplicate: the copy reads %s, want A", got)
		}
	})
}

// altDxfs returns a styles part whose dxfs holds cfDxfs[0], an
// mc:AlternateContent whose Choice holds choice and whose Fallback
// holds cfDxfs[1], then cfDxfs[2] (count 3: the AlternateContent is one
// entry), the shape apache-poi style-alternate-content.xlsx has.
func altDxfs(choice string) string {
	return `<styleSheet xmlns="` + xlsxtest.NSMain + `" xmlns:mc="` + nsMC + `">` +
		`<fonts count="1"><font/></fonts><fills count="1"><fill/></fills><borders count="1"><border/></borders>` +
		`<cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="1"><xf xfId="0"/></cellXfs>` +
		`<dxfs count="3">` + cfDxfs[0] +
		`<mc:AlternateContent><mc:Choice xmlns:hs="urn:test:hs" Requires="hs">` + choice + `</mc:Choice><mc:Fallback>` + cfDxfs[1] + `</mc:Fallback></mc:AlternateContent>` +
		cfDxfs[2] + `</dxfs></styleSheet>`
}

// altDxfsBook is a workbook with altDxfs(choice) and rules naming
// dxfIds 0, 1 and 2 on A1:A5, B1:B5 and C1:C5.
func altDxfsBook(choice string) xlsxtest.Book {
	b := brokenStylesBook(altDxfs(choice))
	b.Sheets[0].Tail = `<conditionalFormatting sqref="A1:A5"><cfRule type="cellIs" dxfId="0" priority="1" operator="greaterThan"><formula>1</formula></cfRule></conditionalFormatting>` +
		`<conditionalFormatting sqref="B1:B5"><cfRule type="cellIs" dxfId="1" priority="2" operator="greaterThan"><formula>1</formula></cfRule></conditionalFormatting>` +
		`<conditionalFormatting sqref="C1:C5"><cfRule type="cellIs" dxfId="2" priority="3" operator="greaterThan"><formula>1</formula></cfRule></conditionalFormatting>`
	return b
}

// TestCondFormatDxfsAlternateContent (rulings C3): a dxfs entry that is
// an mc:AlternateContent is its Fallback's dxf, as in cellXfs. With
// one-entry branches the rule naming dxfId 1 reads the Fallback's
// format and the one naming 2 the third entry's; a new dxf is appended
// as entry 3 (count 4) and reads back. With branches of unequal length,
// the rules past the AlternateContent show no format and a note, the one
// before it still does, and a set that must append a dxf is
// unreadable_target at the rule's dxf. Before, any element but a dxf in
// dxfs left every rule's format out and refused every new dxf.
func TestCondFormatDxfsAlternateContent(t *testing.T) {
	xlsxtest.Skip(t, func() {
		const choice = `<dxf><font><b/></font></dxf>`
		in, data := hlWrite(t, altDxfsBook(choice))
		const want = `[{"at":"Sheet1!A1:A5","rules":[{"type":"cell_is","priority":1,"operator":"greater_than","formulas":["=1"],` + cfDxf0 + `}]},` +
			`{"at":"Sheet1!B1:B5","rules":[{"type":"cell_is","priority":2,"operator":"greater_than","formulas":["=1"],` + cfDxf1 + `}]},` +
			`{"at":"Sheet1!C1:C5","rules":[{"type":"cell_is","priority":3,"operator":"greater_than","formulas":["=1"],` + cfDxf2 + `}]}]`
		if got := condFormatsOf(t, data, "Sheet1!A1:C5"); got != want {
			t.Errorf("read:\n got %s\nwant %s", got, want)
		}
		_, written := runPlan(t, in, setCF("Sheet1!D1:D5", madeDxfA))
		if count, list := dxfsOf(t, written); count != "4" || len(list) != 5 {
			t.Errorf("append: dxfs count %s, %d dxf elements; want 4 and 5 (the AlternateContent holds two)", count, len(list))
		}
		parts, err := xlsxtest.Parts(written)
		if err != nil {
			t.Fatal(err)
		}
		if !strings.Contains(string(parts["xl/worksheets/sheet1.xml"]), `dxfId="3"`) {
			t.Errorf("append: the new rule does not name dxfId 3: %s", parts["xl/worksheets/sheet1.xml"])
		}
		if got := condFormatsOf(t, written, "Sheet1!D1:D5"); !strings.Contains(got, madeDxfAShown) {
			t.Errorf("append: D reads %s, want A", got)
		}
		res, _ := runPlan(t, in, setCF("Sheet1!D1:D5", madeDxfA), deleteCF("Sheet1!D1:D5"))
		wantNoOp(t, "set then delete", res)

		in, data = hlWrite(t, altDxfsBook(choice+choice))
		c, err := read.Cells(data, read.CellsRequest{Range: "Sheet1!A1:C5"}, read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		got, err := cli.Marshal(c.ConditionalFormats)
		if err != nil {
			t.Fatal(err)
		}
		if !strings.Contains(string(got), `"at":"Sheet1!A1:A5","rules":[{"type":"cell_is","priority":1,"operator":"greater_than","formulas":["=1"],`+cfDxf0) ||
			strings.Count(string(got), `"dxf"`) != 1 {
			t.Errorf("unequal branches: %s, want A's format alone", got)
		}
		for _, at := range []string{"Sheet1!B1:B5", "Sheet1!C1:C5"} {
			if !hasNote(c.Notes, at, "mc:AlternateContent") {
				t.Errorf("unequal branches: no note at %s: %+v", at, c.Notes)
			}
		}
		_, err = Run(in, ops.NewPlan(setCF("Sheet1!D1:D5", madeDxfA)), Options{DryRun: true})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != "ops[0].rules[0].dxf" {
			t.Errorf("unequal branches, a new dxf: %v, want unreadable_target at ops[0].rules[0].dxf", err)
		}
	})
}

// TestCondFormatDxfsAlternateContentCorpus (rulings C3) on apache-poi
// style-alternate-content.xlsx, whose dxfs holds 29 dxf elements in 18
// entries (11 Hancell mc:AlternateContent): a conditional format with a
// new dxf names dxfId 18, the list's count goes to 19, and it reads
// back; set then deleted, it writes nothing.
func TestCondFormatDxfsAlternateContentCorpus(t *testing.T) {
	dir := xlsxCorpus(t)
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	in := filepath.Join(dir, "repos", "apache-poi", "test-data", "spreadsheet", "style-alternate-content.xlsx")
	data, err := os.ReadFile(in) //nolint:gosec // corpus file
	if err != nil {
		t.Fatal(err)
	}
	if count, list := dxfsOf(t, data); count != "18" || len(list) != 29 {
		t.Fatalf("input dxfs count %s, %d dxf elements; want 18 and 29", count, len(list))
	}
	wb, err := read.Workbook(data, read.Options{})
	if err != nil || len(wb.Sheets) == 0 {
		t.Fatalf("read: %v", err)
	}
	at := model.Area(wb.Sheets[0].Name, 1, 20, 5, 20)
	_, written := runPlan(t, in, setCF(at, madeDxfA))
	if count, list := dxfsOf(t, written); count != "19" || len(list) != 30 {
		t.Errorf("dxfs count %s, %d dxf elements; want 19 and 30", count, len(list))
	}
	parts, err := xlsxtest.Parts(written)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(string(parts["xl/worksheets/sheet1.xml"]), `dxfId="18"`) {
		t.Errorf("the new rule does not name dxfId 18")
	}
	if got := condFormatsOf(t, written, at); !strings.Contains(got, madeDxfAShown) {
		t.Errorf("read back %s, want A", got)
	}
	res, _ := runPlan(t, in, setCF(at, madeDxfA), deleteCF(at))
	wantNoOp(t, "set then delete", res)
}

// TestCondFormatSetDeleteCorpus (rulings A5): on every corpus workbook
// with a conditional format, a conditional format with a new dxf set on
// the first sheet's XFC1048570:XFC1048576 (far from any data) and
// deleted again writes nothing, or is refused as the set alone is (a
// broken file, a sheet that is not a worksheet). It logs the counts.
func TestCondFormatSetDeleteCorpus(t *testing.T) {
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
		parts, err := xlsxtest.Parts(data)
		if err != nil {
			(*r)["not a zip"]++
			return
		}
		hasCF := false
		for name, b := range parts {
			if strings.HasPrefix(name, "xl/worksheets/") && strings.Contains(string(b), "conditionalFormatting") {
				hasCF = true
				break
			}
		}
		if !hasCF {
			(*r)["no conditional format"]++
			return
		}
		(*r)["with conditional formats"]++
		wb, err := read.Workbook(data, read.Options{})
		if err != nil || len(wb.Sheets) == 0 {
			(*r)["no summary"]++
			return
		}
		at := model.Area(wb.Sheets[0].Name, 1048570, 16383, 1048576, 16383)
		out := filepath.Join(t.TempDir(), "out.xlsx")
		got, err := Run(f.Path, ops.NewPlan(setCF(at, madeDxfA), deleteCF(at)), Options{Out: out})
		if err != nil {
			var e *cli.Error
			if !errors.As(err, &e) || !corpusRefusals[e.Code] {
				t.Errorf("set then delete: %v", err)
				(*r)["BUG"]++
				return
			}
			_, alone := Run(f.Path, ops.NewPlan(setCF(at, madeDxfA)), Options{DryRun: true})
			var e2 *cli.Error
			if !errors.As(alone, &e2) || e2.Code != e.Code {
				t.Errorf("set then delete refused %v, the set alone %v", err, alone)
			}
			(*r)["refused "+e.Code+": "+classify(e)]++
			return
		}
		if len(got.Parts) != 0 || got.Saved != "" {
			t.Errorf("set then delete wrote %v", got.Parts)
			(*r)["wrote"]++
			return
		}
		(*r)["no-op"]++
	})
	total := map[string]int{}
	for _, x := range res {
		for k, v := range x.Value {
			total[k] += v
		}
	}
	for _, k := range slices.Sorted(maps.Keys(total)) {
		t.Logf("%s: %d", k, total[k])
	}
}
