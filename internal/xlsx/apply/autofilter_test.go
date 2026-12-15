package apply

import (
	"bytes"
	"errors"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/soffice"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Sheet filters: read shows a sheet's autoFilter in auto_filter,
// range.set_auto_filter and range.delete_auto_filter write it with the
// sheet's _xlnm._FilterDatabase name, and the write takes back what
// read shows.

// The filters of afBook, as the corpus stores them: Budget's has no
// criteria but a button setting and a sort state (libreoffice
// autofilterShowButton.xlsx, tdf95640.xlsx); Filtered's a values list
// and two custom conditions (tdf140469.xlsx, autofilter.xlsx), with the
// row they hide hidden; Stale has no filter but the hidden name Excel
// leaves when one is removed (apache-poi bug66827.xlsx).
const (
	afBudget   = `<autoFilter ref="A1:C5"><filterColumn colId="1" hiddenButton="1"/><sortState ref="A2:C5"><sortCondition ref="B2:B5"/></sortState></autoFilter>`
	afFiltered = `<autoFilter ref="A1:B4"><filterColumn colId="0"><filters><filter val="East"/><filter val="A &amp; B"/></filters></filterColumn><filterColumn colId="1"><customFilters and="1"><customFilter operator="greaterThan" val="5"/><customFilter operator="lessThan" val="9"/></customFilters></filterColumn></autoFilter>`
	afNames    = `<definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Budget!$A$1:$C$5</definedName>` +
		`<definedName name="_xlnm._FilterDatabase" localSheetId="1" hidden="1">Filtered!$A$1:$B$4</definedName>` +
		`<definedName name="rate">0.2</definedName>` +
		`<definedName name="_xlnm._FilterDatabase" localSheetId="3" hidden="1">Stale!$A$1:$B$9</definedName>`
	afWorkbook = "xl/workbook.xml"
)

// afBook is the filter workbook: Budget, Filtered, Plain (no filter, a
// table T on E1:F3) and Stale.
func afBook() xlsxtest.Book {
	return xlsxtest.Book{
		DefinedNames: afNames,
		Sheets: []xlsxtest.Sheet{
			{Name: "Budget", Dimension: "A1:C5", Rows: `<row r="1"><c r="A1" t="inlineStr"><is><t>Item</t></is></c><c r="B1"><v>1</v></c></row><row r="5"><c r="C5"><v>2</v></c></row>`, Tail: afBudget},
			{Name: "Filtered", Dimension: "A1:B4", Rows: `<row r="1"><c r="A1" t="inlineStr"><is><t>Region</t></is></c></row><row r="3" hidden="1"><c r="B3"><v>1</v></c></row>`, Tail: afFiltered},
			{Name: "Plain", Dimension: "A1", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`,
				Tables: []string{`<table id="1" name="T" displayName="T" ref="E1:F3"><autoFilter ref="E1:F3"/><tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns></table>`}},
			{Name: "Stale", Dimension: "A1", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
		}}
}

// The read forms of afBook's filters.
const (
	afBudgetRead   = `{"at":"Budget!A1:C5"}`
	afFilteredRead = `{"at":"Filtered!A1:B4","columns":[{"column":"A","values":["East","A & B"]},{"column":"B","custom":[{"operator":"greater_than","value":"5"},{"operator":"less_than","value":"9"}],"and":true}]}`
)

// autoFilterOf is read --range rng's auto_filter, as JSON ("null" when
// read shows none), and the notes.
func autoFilterOf(t *testing.T, data []byte, rng string) (string, *read.CellsResult) {
	t.Helper()
	req := read.CellsRequest{Range: rng}
	if strings.HasPrefix(rng, "sheet:") {
		req = read.CellsRequest{Sheet: rng}
	}
	c, err := read.Cells(data, req, read.Options{})
	if err != nil {
		return "error: " + err.Error(), nil
	}
	b, err := cli.Marshal(c.AutoFilter)
	if err != nil {
		t.Fatal(err)
	}
	return string(b), c
}

// sendBackAutoFilter is the range.set_auto_filter that writes e as read
// shows it.
func sendBackAutoFilter(e read.AutoFilterEntry) *ops.RangeSetAutoFilter {
	o := &ops.RangeSetAutoFilter{At: ops.AtRange(e.At)}
	for _, c := range e.Columns {
		fc := ops.FilterColumn{Column: c.Column, Values: c.Values}
		if c.Values != nil || c.Blank {
			fc.Blank = ops.Ptr(c.Blank)
		}
		if c.Custom != nil {
			fc.And = ops.Ptr(c.And)
			for _, cf := range c.Custom {
				fc.Custom = append(fc.Custom, ops.CustomFilter{Operator: cf.Operator, Value: cf.Value})
			}
		}
		o.Columns = append(o.Columns, fc)
	}
	return o
}

// TestAutoFilterRead: read --sheet shows a sheet's filter with the
// criteria it can show, the rest noted; --range shows it when the range
// meets it; a sheet without one shows none.
func TestAutoFilterRead(t *testing.T) {
	_, data := hlWrite(t, afBook())
	for rng, want := range map[string]string{
		"sheet:Budget":   afBudgetRead,
		"Budget!C5":      afBudgetRead,
		"Budget!D1:H9":   "null",
		"sheet:Filtered": afFilteredRead,
		"sheet:Plain":    "null",
		"sheet:Stale":    "null",
	} {
		if got, _ := autoFilterOf(t, data, rng); got != want {
			t.Errorf("%s:\n got %s\nwant %s", rng, got, want)
		}
	}
	_, c := autoFilterOf(t, data, "sheet:Budget")
	if !hasNote(c.Notes, "Budget!A1:C5", "button setting on column B") || !hasNote(c.Notes, "Budget!A1:C5", "sort state") {
		t.Errorf("notes %+v", c.Notes)
	}
}

// TestAutoFilterReadLeftOut: criteria read cannot show are left out of
// columns with a note; a filter that cannot be read, or whose range
// does not parse, is left out with a note.
func TestAutoFilterReadLeftOut(t *testing.T) {
	for _, tc := range []struct{ tail, want, note string }{
		// libreoffice dateAutofilter.xlsx, tdf143068_top10filter.xlsx
		{`<autoFilter ref="A1:B4"><filterColumn colId="1"><filters><dateGroupItem year="2017" dateTimeGrouping="year"/></filters></filterColumn></autoFilter>`, `{"at":"Budget!A1:B4"}`, "dateGroupItem"},
		{`<autoFilter ref="A1:A11"><filterColumn colId="0"><top10 val="4" filterVal="7"/></filterColumn></autoFilter>`, `{"at":"Budget!A1:A11"}`, "top10"},
		{`<autoFilter ref="A1:A4"><filterColumn colId="3"><filters><filter val="1"/></filters></filterColumn></autoFilter>`, `{"at":"Budget!A1:A4"}`, "outside its range"},
		{`<autoFilter ref="#REF!"/>`, `null`, "does not parse"},
		{`<autoFilter ref="A1:B2"><filterColumn colId="0"/><filterColumn colId="0"/></autoFilter>`, `null`, "cannot be read"},
	} {
		b := afBook()
		b.Sheets[0].Tail = tc.tail
		_, data := hlWrite(t, b)
		got, c := autoFilterOf(t, data, "sheet:Budget")
		if got != tc.want {
			t.Errorf("%s:\n got %s\nwant %s", tc.tail, got, tc.want)
		}
		found := false
		for _, n := range c.Notes {
			found = found || strings.Contains(n.Reason, tc.note)
		}
		if !found {
			t.Errorf("%s: no note with %q: %+v", tc.tail, tc.note, c.Notes)
		}
	}
}

// afCase is one writing case of TestAutoFilterWrite: the plan, then
// substrings the sheet part (sheet, 1-based) and the workbook must and
// must not hold, and whether the workbook stays byte for byte.
type afCase struct {
	name            string
	plan            *ops.Plan
	sheet           int
	has, hasNot     []string
	names, namesNot []string
	workbookSame    bool
}

// afCases are the writing cases.
func afCases() []afCase {
	return []afCase{
		{name: "new filter", plan: ops.NewPlan(&ops.RangeSetAutoFilter{At: ops.AtRange("Plain!A1:C10")}), sheet: 3,
			has:   []string{`</sheetData><autoFilter ref="A1:C10"/>`},
			names: []string{afNames[:len(afNames)-len(`<definedName name="_xlnm._FilterDatabase" localSheetId="3" hidden="1">Stale!$A$1:$B$9</definedName>`)], `Stale!$A$1:$B$9</definedName><definedName name="_xlnm._FilterDatabase" localSheetId="2" hidden="1">Plain!$A$1:$C$10</definedName></definedNames>`}},
		{name: "one cell", plan: ops.NewPlan(&ops.RangeSetAutoFilter{At: ops.AtRange("Plain!B2")}), sheet: 3,
			has: []string{`<autoFilter ref="B2"/>`}, names: []string{`localSheetId="2" hidden="1">Plain!$B$2:$B$2</definedName>`}},
		{name: "move a filter without criteria", plan: ops.NewPlan(&ops.RangeSetAutoFilter{At: ops.AtRange("Budget!A1:D9")}), sheet: 1,
			has: []string{`<autoFilter ref="A1:D9"></autoFilter>`}, hasNot: []string{"sortState", "filterColumn"},
			names: []string{`localSheetId="0" hidden="1">Budget!$A$1:$D$9</definedName>`}, namesNot: []string{"Budget!$A$1:$C$5"}},
		{name: "a filter where the stale name points", plan: ops.NewPlan(&ops.RangeSetAutoFilter{At: ops.AtRange("Stale!A1:B9")}), sheet: 4,
			has: []string{`<autoFilter ref="A1:B9"/>`}, workbookSame: true},
		{name: "the stale name follows a new filter", plan: ops.NewPlan(&ops.RangeSetAutoFilter{At: ops.AtRange("Stale!A1:C3")}), sheet: 4,
			has: []string{`<autoFilter ref="A1:C3"/>`}, names: []string{`localSheetId="3" hidden="1">Stale!$A$1:$C$3</definedName></definedNames>`}, namesNot: []string{"$B$9"}},
		{name: "delete at the sheet keeps the name", plan: ops.NewPlan(&ops.RangeDeleteAutoFilter{At: ops.AtText("sheet:Budget")}), sheet: 1,
			hasNot: []string{"autoFilter"}, workbookSame: true},
		{name: "delete at a range holding it", plan: ops.NewPlan(&ops.RangeDeleteAutoFilter{At: ops.AtText("Budget!A1:Z99")}), sheet: 1,
			hasNot: []string{"autoFilter"}, workbookSame: true},
		{name: "set then delete then set", plan: ops.NewPlan(
			&ops.RangeSetAutoFilter{At: ops.AtRange("Plain!A1:B2")}, &ops.RangeDeleteAutoFilter{At: ops.AtText("sheet:Plain")}, &ops.RangeSetAutoFilter{At: ops.AtRange("Plain!A1:A3")}), sheet: 3,
			has: []string{`<autoFilter ref="A1:A3"/>`}, names: []string{`Plain!$A$1:$A$3`}, namesNot: []string{`Plain!$A$1:$B$2`}},
		{name: "column.insert moves the filtered columns", plan: ops.NewPlan(&ops.ColumnInsert{At: ops.AtCols("Filtered!B:B"), Position: ops.Before}), sheet: 2,
			has:   []string{`<autoFilter ref="A1:C4"><filterColumn colId="0"><filters>`, `<filterColumn colId="2"><customFilters and="1">`},
			names: []string{`localSheetId="1" hidden="1">Filtered!$A$1:$C$4</definedName>`}},
		{name: "column.delete drops a deleted column's criteria", plan: ops.NewPlan(&ops.ColumnDelete{At: ops.AtCols("Filtered!A:A")}), sheet: 2,
			has: []string{`<autoFilter ref="A1:A4"><filterColumn colId="0"><customFilters and="1">`}, hasNot: []string{"East"},
			names: []string{`localSheetId="1" hidden="1">Filtered!$A$1:$A$4</definedName>`}},
		{name: "row.insert grows the filter and its sort state", plan: ops.NewPlan(&ops.RowInsert{At: ops.AtRows("Budget!3:3"), Position: ops.Before}), sheet: 1,
			has:   []string{`<autoFilter ref="A1:C6"><filterColumn colId="1" hiddenButton="1"/><sortState ref="A2:C6"><sortCondition ref="B2:B6"/>`},
			names: []string{`Budget!$A$1:$C$6`}},
		{name: "sheet.rename rewrites the name", plan: ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:Budget"), Name: "Q1 Budget"}), sheet: 1,
			has: []string{afBudget}, names: []string{`localSheetId="0" hidden="1">'Q1 Budget'!$A$1:$C$5</definedName>`}},
		{name: "sheet.delete renumbers the names after it", plan: ops.NewPlan(&ops.SheetDelete{At: ops.AtSheet("sheet:Plain")}),
			names: []string{`localSheetId="2" hidden="1">Stale!$A$1:$B$9</definedName>`}},
		{name: "sheet.delete drops the deleted sheet's name", plan: ops.NewPlan(&ops.SheetDelete{At: ops.AtSheet("sheet:Budget")}),
			names: []string{`localSheetId="0" hidden="1">Filtered!$A$1:$B$4</definedName>`}, namesNot: []string{"Budget!"}},
	}
}

// definedNamesOf is the workbook's definedNames element in data.
func definedNamesOf(t *testing.T, data []byte) string {
	t.Helper()
	return regexp.MustCompile(`<definedNames>.*</definedNames>`).FindString(partOf(t, data, afWorkbook))
}

// TestAutoFilterWrite: each writing case through Run with the real
// gate: the sheet part and the defined names after the plan, untouched
// parts byte for byte, determinism and atomicity under injected save
// faults.
func TestAutoFilterWrite(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, c := range afCases() {
			t.Run(c.name, func(t *testing.T) {
				in, before := hlWrite(t, afBook())
				out := filepath.Join(t.TempDir(), "out.xlsx")
				res, err := Run(in, c.plan, Options{Out: out})
				if err != nil {
					t.Fatal(err)
				}
				written, err := os.ReadFile(out) //nolint:gosec // test output
				if err != nil {
					t.Fatal(err)
				}
				part := "xl/worksheets/sheet" + string(rune('0'+c.sheet)) + ".xml"
				sx := ""
				if c.sheet > 0 {
					sx = partOf(t, written, part)
				}
				for _, s := range c.has {
					if !strings.Contains(sx, s) {
						t.Errorf("%s lacks %s:\n%s", part, s, sx)
					}
				}
				for _, s := range c.hasNot {
					if strings.Contains(sx, s) {
						t.Errorf("%s keeps %s:\n%s", part, s, sx)
					}
				}
				names := definedNamesOf(t, written)
				for _, s := range c.names {
					if !strings.Contains(names, s) {
						t.Errorf("names lack %s:\n%s", s, names)
					}
				}
				for _, s := range c.namesNot {
					if strings.Contains(names, s) {
						t.Errorf("names keep %s:\n%s", s, names)
					}
				}
				if same := partOf(t, written, afWorkbook) == partOf(t, before, afWorkbook); same != c.workbookSame {
					t.Errorf("workbook unchanged %v, want %v", same, c.workbookSame)
				}
				checkUntouched(t, before, written, res.Parts)
				checkUnitsRoundTrip(t, written, res)
				again := filepath.Join(t.TempDir(), "again.xlsx")
				if _, err := Run(in, c.plan, Options{Out: again}); err != nil {
					t.Fatal(err)
				}
				if b, _ := os.ReadFile(again); !bytes.Equal(b, written) { //nolint:gosec // test output
					t.Error("a second run wrote different bytes")
				}
				checkAtomic(t, in, before, c.plan)
			})
		}
	})
}

// TestAutoFilterReadAfterWrite: a new and a moved filter read back as
// set, and the name read --kind workbook lists follows it.
func TestAutoFilterReadAfterWrite(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, afBook())
		out := filepath.Join(t.TempDir(), "out.xlsx")
		p := ops.NewPlan(&ops.RangeSetAutoFilter{At: ops.AtRange("Plain!A1:C10")}, &ops.RangeSetAutoFilter{At: ops.AtRange("Budget!B2:D9")})
		if _, err := Run(in, p, Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		data, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		for rng, want := range map[string]string{"sheet:Plain": `{"at":"Plain!A1:C10"}`, "sheet:Budget": `{"at":"Budget!B2:D9"}`, "sheet:Filtered": afFilteredRead} {
			if got, _ := autoFilterOf(t, data, rng); got != want {
				t.Errorf("%s: %s, want %s", rng, got, want)
			}
		}
		wb, err := read.Workbook(data, read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		b, err := cli.Marshal(wb.Names)
		if err != nil {
			t.Fatal(err)
		}
		for _, want := range []string{`{"name":"_xlnm._FilterDatabase","scope":"sheet:Plain","refers_to":"=Plain!$A$1:$C$10","hidden":true}`, `{"name":"_xlnm._FilterDatabase","scope":"sheet:Budget","refers_to":"=Budget!$B$2:$D$9","hidden":true}`} {
			if !strings.Contains(string(b), want) {
				t.Errorf("names lack %s: %s", want, b)
			}
		}
	})
}

// TestAutoFilterIdentity: every filter read shows, sent back as
// range.set_auto_filter (its criteria included), the same at without
// columns, a delete on a sheet without a filter and one over cells
// outside a filter write nothing.
func TestAutoFilterIdentity(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, before := hlWrite(t, afBook())
		var specs []ops.Spec
		for _, s := range []string{"sheet:Budget", "sheet:Filtered"} {
			c, err := read.Cells(before, read.CellsRequest{Sheet: s}, read.Options{})
			if err != nil || c.AutoFilter == nil {
				t.Fatalf("%s: %v %+v", s, err, c)
			}
			specs = append(specs, sendBackAutoFilter(*c.AutoFilter), &ops.RangeSetAutoFilter{At: ops.AtRange(c.AutoFilter.At)})
		}
		specs = append(specs, &ops.RangeDeleteAutoFilter{At: ops.AtText("sheet:Plain")}, &ops.RangeDeleteAutoFilter{At: ops.AtText("Budget!E1:H9")},
			&ops.RangeDeleteAutoFilter{At: ops.AtText("sheet:Stale")})
		out := filepath.Join(t.TempDir(), "out.xlsx")
		res, err := Run(in, ops.NewPlan(specs...), Options{Out: out})
		if err != nil {
			t.Fatal(err)
		}
		if res.Saved != "" || len(res.Parts) != 0 || len(res.Changed) != 0 {
			t.Errorf("identity write: saved %q parts %v changed %s", res.Saved, res.Parts, res.Changed)
		}
		if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
			t.Error("an identity write wrote a file")
		}
	})
}

// TestAutoFilterRefused: each refusal's code, path and detail, and that
// a refused plan writes nothing.
func TestAutoFilterRefused(t *testing.T) {
	xlsxtest.Skip(t, func() {
		two := afBook()
		two.Sheets[0].Tail = `<autoFilter ref="A1:B2"/><autoFilter ref="A1:B3"/>`
		for _, tc := range []struct {
			name             string
			book             xlsxtest.Book
			op               ops.Spec
			code, path, want string
		}{
			{"move a filter with criteria", afBook(), &ops.RangeSetAutoFilter{At: ops.AtRange("Filtered!A1:B9")}, cli.CodeOperationFailed, "at", "auto_filter Filtered!A1:B4"},
			{"delete a filter with criteria", afBook(), &ops.RangeDeleteAutoFilter{At: ops.AtText("sheet:Filtered")}, cli.CodeOperationFailed, "at", "auto_filter Filtered!A1:B4"},
			{"change criteria", afBook(), &ops.RangeSetAutoFilter{At: ops.AtRange("Filtered!A1:B4"), Columns: []ops.FilterColumn{{Column: "A", Values: []string{"West"}}}}, cli.CodeOperationFailed, "columns", ""},
			{"clear criteria", afBook(), &ops.RangeSetAutoFilter{At: ops.AtRange("Filtered!A1:B4"), Columns: []ops.FilterColumn{}}, cli.CodeOperationFailed, "columns", ""},
			{"criteria on a new filter", afBook(), &ops.RangeSetAutoFilter{At: ops.AtRange("Plain!A1:B4"), Columns: []ops.FilterColumn{{Column: "A", Values: []string{"East"}}}}, cli.CodeOperationFailed, "columns", ""},
			{"over a table", afBook(), &ops.RangeSetAutoFilter{At: ops.AtRange("Plain!A1:E2")}, cli.CodeOperationFailed, "at", "T"},
			{"a range that cuts the filter", afBook(), &ops.RangeDeleteAutoFilter{At: ops.AtText("Budget!A1:B2")}, cli.CodeOperationFailed, "at", "Budget!A1:C5"},
			{"two autoFilter elements", two, &ops.RangeSetAutoFilter{At: ops.AtRange("Budget!A1:B9")}, cli.CodeUnreadableTarget, "at", ""},
			{"no such sheet", afBook(), &ops.RangeDeleteAutoFilter{At: ops.AtText("sheet:Nope")}, cli.CodeNotFound, "at", ""},
		} {
			t.Run(tc.name, func(t *testing.T) {
				in, before := hlWrite(t, tc.book)
				out := filepath.Join(t.TempDir(), "out.xlsx")
				_, err := Run(in, ops.NewPlan(&ops.RangeSetAutoFilter{At: ops.AtRange("Stale!A1:A2")}, tc.op), Options{Out: out})
				code, path := errCodePath(err)
				if code != tc.code || !strings.HasSuffix(path, tc.path) {
					t.Fatalf("got %s at %s (%v), want %s at %s", code, path, err, tc.code, tc.path)
				}
				if tc.want != "" && errDetail(err) != tc.want {
					t.Errorf("detail: %v, want %q", err, tc.want)
				}
				if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
					t.Error("a refused plan wrote a file")
				}
				if b, _ := os.ReadFile(in); !bytes.Equal(b, before) { //nolint:gosec // test input
					t.Error("a refused plan changed the input")
				}
			})
		}
	})
}

// errDetail is the first contract error's detail in err.
func errDetail(err error) string {
	var es cli.Errors
	if errors.As(err, &es) && len(es) > 0 {
		return es[0].Detail
	}
	var e *cli.Error
	if errors.As(err, &e) {
		return e.Detail
	}
	return ""
}

// TestAutoFilterLibreOffice: LibreOffice, converting a written workbook
// to xlsx again (a render check, not a validity check: no Office app is
// run), keeps the filter the plan wrote with its range, writes its own
// _xlnm._FilterDatabase for it, and has no filter where the plan
// removed one. Needs DD_SOFFICE or soffice.
func TestAutoFilterLibreOffice(t *testing.T) {
	bin := soffice.Find(os.Getenv("DD_SOFFICE"), "soffice", soffice.DefaultPaths...)
	if bin == "" {
		t.Skip("no LibreOffice (set DD_SOFFICE)")
	}
	xlsxtest.Skip(t, func() {
		b := afBook()
		b.Sheets[2].Tables = nil
		in, _ := hlWrite(t, b)
		dir := t.TempDir()
		out := filepath.Join(dir, "written.xlsx")
		p := ops.NewPlan(
			&ops.RangeSet{At: ops.AtRange("Plain!A1:B3"), Values: ops.Grid{{ops.Str("Region"), ops.Str("Q1")}, {ops.Str("East"), ops.Num(1)}, {ops.Str("West"), ops.Num(2)}}},
			&ops.RangeSetAutoFilter{At: ops.AtRange("Plain!A1:B3")},
			&ops.RangeDeleteAutoFilter{At: ops.AtText("sheet:Budget")})
		if _, err := Run(in, p, Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		profile := (&url.URL{Scheme: "file", Path: filepath.ToSlash(filepath.Join(dir, "profile"))}).String()
		conv := filepath.Join(dir, "conv")
		if b, err := soffice.Run(soffice.Within(t, 2*time.Minute), "", bin, "-env:UserInstallation="+profile, "--headless", "--norestore", "--nologo",
			"--nodefault", "--nolockcheck", "--convert-to", "xlsx", "--outdir", conv, out); err != nil {
			t.Fatalf("soffice: %v: %s", err, b)
		}
		data, err := os.ReadFile(filepath.Join(conv, "written.xlsx")) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if got, _ := autoFilterOf(t, data, "sheet:Plain"); got != `{"at":"Plain!A1:B3"}` {
			t.Errorf("Plain: LibreOffice's filter %s", got)
		}
		if got, _ := autoFilterOf(t, data, "sheet:Budget"); got != "null" {
			t.Errorf("Budget: LibreOffice kept the removed filter: %s", got)
		}
		if got, _ := autoFilterOf(t, data, "sheet:Filtered"); !strings.Contains(got, `"values":["East","A & B"]`) {
			t.Errorf("Filtered: LibreOffice's filter %s", got)
		}
		if names := definedNamesOf(t, data); !strings.Contains(names, "Plain!$A$1:$B$3") {
			t.Errorf("LibreOffice's names: %s", names)
		}
	})
}
