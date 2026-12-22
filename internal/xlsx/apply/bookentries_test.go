package apply

import (
	"errors"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// entriesRun applies specs to book, whose parts change rewrites first
// (nil: none), and returns the output's parts.
func entriesRun(t *testing.T, book xlsxtest.Book, change func(name, body string) string, specs ...ops.Spec) (map[string][]byte, error) {
	t.Helper()
	data, err := book.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	in, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	names := make([]string, 0, len(in))
	for name := range in {
		names = append(names, name)
	}
	slices.Sort(names)
	var members []opc.ZipMember
	for _, name := range names {
		body := string(in[name])
		if change != nil {
			body = change(name, body)
		}
		members = append(members, opc.ZipMember{Name: name, Body: body})
	}
	if data, err = opc.BuildZip(members...); err != nil {
		t.Fatal(err)
	}
	dir := t.TempDir()
	src, dst := filepath.Join(dir, "in.xlsx"), filepath.Join(dir, "out.xlsx")
	if err := os.WriteFile(src, data, 0o600); err != nil {
		t.Fatal(err)
	}
	if _, err := Run(src, ops.NewPlan(specs...), Options{Out: dst}); err != nil {
		return nil, err
	}
	if data, err = os.ReadFile(dst); err != nil { //nolint:gosec // test output
		t.Fatal(err)
	}
	out, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	return out, nil
}

// entriesRefused checks that err is an operation_failed at path.
func entriesRefused(t *testing.T, err error, path string) {
	t.Helper()
	var e *cli.Error
	if !errors.As(err, &e) || e.Code != cli.CodeOperationFailed || e.Path != path {
		t.Errorf("got %v, want operation_failed at %s", err, path)
	}
}

// TestNameAddTableName: a defined name is not a table's name, in the
// input or made by the plan, in any scope and case.
func TestNameAddTableName(t *testing.T) {
	xlsxtest.Skip(t, func() {
		book := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
			{Name: "Data", Rows: `<row r="1"><c r="A1" t="inlineStr"><is><t>H</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row>`,
				Tables: []string{`<table id="1" name="Sales" displayName="Sales" ref="A1:A2"><autoFilter ref="A1:A2"/><tableColumns count="1"><tableColumn id="1" name="H"/></tableColumns></table>`}},
			{Name: "Other"},
		}}
		_, err := entriesRun(t, book, nil, &ops.NameAdd{Name: "SALES", RefersTo: "=1"})
		entriesRefused(t, err, "ops[0].name")
		_, err = entriesRun(t, book, nil, &ops.NameAdd{Name: "sales", RefersTo: "=1", Scope: &ops.NameScope{Sheet: "Other"}})
		entriesRefused(t, err, "ops[0].name")
		_, err = entriesRun(t, book, nil, &ops.NameAdd{Name: "Free", RefersTo: "=1"}, &ops.TableDelete{At: ops.AtTable("table:Sales")}, &ops.NameAdd{Name: "Sales", RefersTo: "=1"})
		if err != nil {
			t.Error(err)
		}
	})
}

// TestStrictSheetRelationship: a sheet added to a Strict workbook, new
// or a copy, has the relationship type of the workbook's own sheets.
func TestStrictSheetRelationship(t *testing.T) {
	xlsxtest.Skip(t, func() {
		strict, ok := ctypes.Rebase(sml.NSRelStrict+"/x", ctypes.RelWorksheet)
		if !ok {
			t.Fatal("no Strict type")
		}
		change := func(_, body string) string {
			return strings.NewReplacer(sml.NSMain, sml.NSStrict, sml.NSRel, sml.NSRelStrict).Replace(body)
		}
		book := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "A"}}}
		out, err := entriesRun(t, book, change, &ops.SheetAdd{Name: "B"}, &ops.SheetDuplicate{At: ops.AtSheet("sheet:A"), Name: "C"})
		if err != nil {
			t.Fatal(err)
		}
		rels := string(out["xl/_rels/workbook.xml.rels"])
		if n := strings.Count(rels, `"`+strict+`"`); n != 3 || strings.Contains(rels, ctypes.RelWorksheet) {
			t.Errorf("relationships: %s", rels)
		}
	})
}

// TestHideChartsheet: a hidden chartsheet is not left selected.
func TestHideChartsheet(t *testing.T) {
	xlsxtest.Skip(t, func() {
		const views = `<sheetViews><sheetView tabSelected="1" zoomScale="90" workbookViewId="0"/></sheetViews>`
		book := xlsxtest.Book{
			Sheets: []xlsxtest.Sheet{{Name: "A"}},
			Parts:  []xlsxtest.Part{{Name: "xl/chartsheets/sheet1.xml", ContentType: ctypes.CTSpreadsheetmlChartsheet, Body: `<chartsheet xmlns="` + sml.NSMain + `"><sheetPr/>` + views + `</chartsheet>`}},
			Rels:   []string{`<Relationship Id="rIdC" Type="` + ctypes.RelChartsheet + `" Target="chartsheets/sheet1.xml"/>`},
		}
		change := func(name, body string) string {
			if name != "xl/workbook.xml" {
				return body
			}
			return strings.Replace(body, `</sheets>`, `<sheet xmlns:r="`+sml.NSRel+`" name="Ch" sheetId="9" r:id="rIdC"/></sheets>`, 1)
		}
		state := "hidden"
		out, err := entriesRun(t, book, change, &ops.SheetSet{At: ops.AtSheet("sheet:Ch"), State: &state})
		if err != nil {
			t.Fatal(err)
		}
		want := strings.Replace(views, ` tabSelected="1"`, "", 1)
		if got := string(out["xl/chartsheets/sheet1.xml"]); !strings.Contains(got, want) {
			t.Errorf("chartsheet: %s", got)
		}
	})
}

// TestDuplicateScopedNamesOnce: a sheet with one name twice, ignoring
// case, is not copied.
func TestDuplicateScopedNamesOnce(t *testing.T) {
	xlsxtest.Skip(t, func() {
		book := xlsxtest.Book{
			DefinedNames: `<definedName name="Rate" localSheetId="0">1</definedName><definedName name="RATE" localSheetId="0">2</definedName><definedName name="rate">3</definedName>`,
			Sheets:       []xlsxtest.Sheet{{Name: "A"}, {Name: "B"}},
		}
		_, err := entriesRun(t, book, nil, &ops.SheetDuplicate{At: ops.AtSheet("sheet:A"), Name: "C"})
		entriesRefused(t, err, "ops[0].at")
	})
}

// TestNameScopeFollowsSheet: a name deleted on one sheet and made on the
// sheet that takes its place is a new name; made on the same sheet, it
// is the input's.
func TestNameScopeFollowsSheet(t *testing.T) {
	xlsxtest.Skip(t, func() {
		const kept = `<definedName name="N" comment="kept" localSheetId="0">1</definedName>`
		book := xlsxtest.Book{DefinedNames: kept, Sheets: []xlsxtest.Sheet{{Name: "A"}, {Name: "B"}}}
		for _, c := range []struct {
			scope string
			want  string
		}{
			{"B", `<definedName name="N" localSheetId="0">1</definedName>`},
			{"A", `<definedName name="N" localSheetId="1">1</definedName>`},
		} {
			out, err := entriesRun(t, book, nil,
				&ops.NameDelete{At: ops.AtName("name:A!N")},
				&ops.SheetReorder{At: ops.AtSheet("sheet:A"), To: ops.AtSheet("sheet:B"), Position: ops.After},
				&ops.NameAdd{Name: "N", RefersTo: "=1", Scope: &ops.NameScope{Sheet: c.scope}})
			if err != nil {
				t.Fatal(err)
			}
			if got := string(out["xl/workbook.xml"]); !strings.Contains(got, c.want) {
				t.Errorf("%s: %s", c.scope, got)
			}
		}
		// The new sheet's id is the deleted one's.
		one := xlsxtest.Book{DefinedNames: strings.Replace(kept, `Id="0"`, `Id="1"`, 1), Sheets: book.Sheets}
		for name, want := range map[string]string{"C": `<definedName name="N" localSheetId="1">1<`, "b": `<definedName name="N" comment="kept" localSheetId="1">1<`} {
			out, err := entriesRun(t, one, nil,
				&ops.SheetDelete{At: ops.AtSheet("sheet:B")},
				&ops.SheetAdd{Name: name},
				&ops.NameAdd{Name: "N", RefersTo: "=1", Scope: &ops.NameScope{Sheet: name}})
			if err != nil {
				t.Fatal(err)
			}
			if got := string(out["xl/workbook.xml"]); !strings.Contains(got, want) {
				t.Errorf("new sheet %s: %s", name, got)
			}
		}
		out, err := entriesRun(t, book, nil,
			&ops.NameDelete{At: ops.AtName("name:A!N")},
			&ops.NameAdd{Name: "N", RefersTo: "=1", Scope: &ops.NameScope{Sheet: "A"}},
			&ops.SheetAdd{Name: "C"})
		if err != nil {
			t.Fatal(err)
		}
		if got := string(out["xl/workbook.xml"]); !strings.Contains(got, kept) {
			t.Errorf("same sheet: %s", got)
		}
	})
}
