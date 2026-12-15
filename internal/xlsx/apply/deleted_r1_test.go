package apply

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// r1Book is tbBook without the defined name that reads T3, so T3 can be
// deleted alone, plus a sheet Side whose table and sheet-scoped name go
// with it, and a formula on Data that reads Side.
func r1Book() xlsxtest.Book {
	b := tbBook()
	b.DefinedNames = `<definedName name="Rate">0.2</definedName>` +
		`<definedName name="Loc" localSheetId="5">Side!$A$1</definedName>`
	b.Sheets = append(b.Sheets, xlsxtest.Sheet{Name: "Side", Dimension: "A1:B3",
		Rows:   `<row r="1"><c r="A1" t="s"><v>3</v></c><c r="B1" t="s"><v>4</v></c></row><row r="2"><c r="A2"><v>1</v></c><c r="B2"><v>2</v></c></row><row r="3"><c r="A3"><v>3</v></c><c r="B3"><v>4</v></c></row>`,
		Tables: []string{`<table id="9" name="TS" displayName="TS" ref="A1:B3" totalsRowShown="0"><autoFilter ref="A1:B3"/><tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns><tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`}})
	// Data!F1 reads Side: deleting Side makes it #REF!.
	b.Sheets[0].Rows += `<row r="6"><c r="F6"><f>Side!A2+1</f><v>2</v></c></row>`
	return b
}

// TestDeletedR1 holds rulings A1 and A2 (R1: deleted is every address
// of a listed kind that resolved in the input and does not resolve in
// the output). An address deleted and made again under the same name is
// not in deleted, and is in changed only when it reads differently; a
// deleted sheet lists itself, then its tables in read's order, then its
// sheet-scoped names.
func TestDeletedR1(t *testing.T) {
	cases := []struct {
		name    string
		specs   []ops.Spec
		deleted []string
		changed []string // the result's changed ids, in order
		noOp    bool     // parts [] and nothing saved
		hazard  string   // a ref-error hazard id the result must have
	}{
		// A1 also asks this plan and the name one below to write nothing
		// (R2): that needs the edit layer to restore the input's table part,
		// relationship and content type, and the name in its place without
		// asking for recalculation (NEEDS-DESIGN, outside this task's files),
		// so only the result fields are asserted.
		{name: "table deleted and made again the same",
			specs:   []ops.Spec{&ops.TableDelete{At: ops.AtTable("table:T3")}, &ops.TableAdd{At: ops.AtRange("Third!A1:A2"), Name: "T3", Style: ops.Ptr("TableStyleMedium2")}},
			changed: []string{}},
		{name: "table deleted and made again elsewhere",
			specs:   []ops.Spec{&ops.TableDelete{At: ops.AtTable("table:T3")}, &ops.TableAdd{At: ops.AtRange("Data!A1:D4"), Name: "T3"}},
			changed: []string{"table:T3"}},
		{name: "name deleted and made again the same",
			specs:   []ops.Spec{&ops.NameDelete{At: ops.AtName("name:Rate")}, &ops.NameAdd{Name: "Rate", RefersTo: "=0.2"}},
			changed: []string{}},
		{name: "sheet deleted and made again",
			specs:   []ops.Spec{&ops.SheetDelete{At: ops.AtSheet("sheet:Side")}, &ops.SheetAdd{Name: "Side"}},
			deleted: []string{"table:TS", "name:Side!Loc"}, changed: []string{"sheet:Data", "sheet:Side"}, hazard: "Data!F6"},
		{name: "sheet deleted",
			specs:   []ops.Spec{&ops.SheetDelete{At: ops.AtSheet("sheet:Side")}},
			deleted: []string{"sheet:Side", "table:TS", "name:Side!Loc"}, hazard: "Data!F6"},
		{name: "sheet with a table deleted",
			specs:   []ops.Spec{&ops.SheetDelete{At: ops.AtSheet("sheet:Third")}},
			deleted: []string{"sheet:Third", "table:T3"}},
		{name: "sheet made, table on it, sheet deleted",
			specs: []ops.Spec{&ops.SheetAdd{Name: "New"}, &ops.CellSet{At: ops.AtCell("New!A1"), Value: ops.Str("h")}, &ops.CellSet{At: ops.AtCell("New!A2"), Value: ops.Str("v")},
				&ops.TableAdd{At: ops.AtRange("New!A1:A2"), Name: "TN"}, &ops.SheetDelete{At: ops.AtSheet("sheet:New")}},
			changed: []string{}, noOp: true},
		{name: "table made on an input sheet, sheet deleted",
			specs: []ops.Spec{&ops.CellSet{At: ops.AtCell("Side!D1"), Value: ops.Str("h")}, &ops.CellSet{At: ops.AtCell("Side!D2"), Value: ops.Str("v")},
				&ops.TableAdd{At: ops.AtRange("Side!D1:D2"), Name: "TN"}, &ops.SheetDelete{At: ops.AtSheet("sheet:Side")}},
			deleted: []string{"sheet:Side", "table:TS", "name:Side!Loc"}, hazard: "Data!F6"},
		{name: "input table deleted, then its sheet",
			specs:   []ops.Spec{&ops.TableDelete{At: ops.AtTable("table:TS")}, &ops.SheetDelete{At: ops.AtSheet("sheet:Side")}},
			deleted: []string{"table:TS", "sheet:Side", "name:Side!Loc"}, hazard: "Data!F6"},
		{name: "sheet renamed, then deleted",
			specs:   []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Gone"}, &ops.SheetDelete{At: ops.AtSheet("sheet:Gone")}},
			deleted: []string{"sheet:Side", "table:TS", "name:Side!Loc"}, hazard: "Data!F6"},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				res, _, out, err := tbRun(t, r1Book(), c.specs...)
				if err != nil {
					t.Fatal(err)
				}
				want := c.deleted
				if want == nil {
					want = []string{}
				}
				if !slices.Equal(res.Deleted, want) {
					t.Errorf("deleted %q, want %q", res.Deleted, want)
				}
				if c.changed != nil && !slices.Equal(res.ChangedIDs, c.changed) {
					t.Errorf("changed %q, want %q", res.ChangedIDs, c.changed)
				}
				if c.noOp && (len(res.Parts) != 0 || res.Saved != "" || res.NewBase != res.Base) {
					t.Errorf("wrote %v, want a no-op", res.Parts)
				}
				if c.hazard != "" && !slices.ContainsFunc(res.Hazards, func(h plan.Hazard) bool { return h.Kind == "ref-error" && h.ID == c.hazard }) {
					t.Errorf("hazards %v lack ref-error %s", res.Hazards, c.hazard)
				}
				for i, id := range res.ChangedIDs {
					if !strings.HasPrefix(id, "table:") || out == nil {
						continue
					}
					if got, want := string(res.Changed[i]), `{"id":"`+id+`",`+strings.TrimPrefix(tableEntry(t, out, id), "{"); got != want {
						t.Errorf("changed %s is %s, read lists %s", id, got, want)
					}
				}
			})
		})
	}
}

// tableEntry is read's tables entry for id in data, as JSON ("" when
// read lists no such table).
func tableEntry(t *testing.T, data []byte, id string) string {
	t.Helper()
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	for _, e := range wb.Tables {
		if strings.EqualFold("table:"+e.Name, id) {
			b, err := cli.Marshal(e)
			if err != nil {
				t.Fatal(err)
			}
			return string(b)
		}
	}
	return ""
}
