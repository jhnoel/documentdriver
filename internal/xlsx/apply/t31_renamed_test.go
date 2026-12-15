package apply

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestRenamedDeleted holds ruling C14: sheet.rename lists the sheet's
// old address in deleted and its new one in changed, and the same for
// the sheet-scoped names that carry the old name. A case-only rename
// lists the old address (as vsdx does for layers, D3); a rename there
// and back lists nothing; a rename then a delete lists only the input's
// addresses. On this workbook the there-and-back plan also writes
// nothing (R2, which another task owns in general).
func TestRenamedDeleted(t *testing.T) {
	cases := []struct {
		name    string
		specs   []ops.Spec
		deleted []string
		changed []string // ids changed must hold (all of them, when exact)
		exact   bool
		noOp    bool // parts [] (R2: holds for the there-and-back plan already)
	}{
		{name: "renamed",
			specs:   []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"}},
			deleted: []string{"sheet:Side", "name:Side!Loc"}, changed: []string{"sheet:Final", "name:Final!Loc"}},
		{name: "renamed in case only",
			specs:   []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "SIDE"}},
			deleted: []string{"sheet:Side", "name:Side!Loc"}, changed: []string{"sheet:SIDE", "name:SIDE!Loc"}},
		{name: "renamed there and back",
			specs:   []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"}, &ops.SheetRename{At: ops.AtSheet("sheet:Final"), Name: "Side"}},
			changed: []string{}, exact: true, noOp: true},
		{name: "renamed twice",
			specs:   []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Mid"}, &ops.SheetRename{At: ops.AtSheet("sheet:Mid"), Name: "Final"}},
			deleted: []string{"sheet:Side", "name:Side!Loc"}, changed: []string{"sheet:Final", "name:Final!Loc"}},
		{name: "renamed, another sheet made under the old name",
			specs:   []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"}, &ops.SheetAdd{Name: "Side"}},
			deleted: []string{"name:Side!Loc"}, changed: []string{"sheet:Final", "name:Final!Loc", "sheet:Side"}},
		{name: "a sheet the plan made, renamed",
			specs:   []ops.Spec{&ops.SheetAdd{Name: "New"}, &ops.SheetRename{At: ops.AtSheet("sheet:New"), Name: "Newer"}},
			changed: []string{"sheet:Newer"}, exact: true},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				// r1Book with Data's dimension made true: with the defective
				// one, the there-and-back plan rewrites Data (its dimension grown)
				// and asks for recalculation, so it writes two parts and lists
				// sheet:Data and sheet:Side in changed (R2, another task).
				b := r1Book()
				b.Sheets[0].Dimension = "A1:F6"
				res, _, _, err := tbRun(t, b, c.specs...)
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
				if c.exact && !slices.Equal(res.ChangedIDs, c.changed) {
					t.Errorf("changed %q, want %q", res.ChangedIDs, c.changed)
				}
				if c.noOp && len(res.Parts) != 0 {
					t.Errorf("wrote %v, want nothing", res.Parts)
				}
				for _, id := range c.changed {
					if !slices.Contains(res.ChangedIDs, id) {
						t.Errorf("changed %q lacks %s", res.ChangedIDs, id)
					}
				}
			})
		})
	}
}

// refBook is a workbook whose row.delete of S!1:1 turns S!B3 (then
// S!B2) and the name N into #REF!, with a conditional format on
// another cell that does not read row 1.
func refBook() xlsxtest.Book {
	return xlsxtest.Book{
		DefinedNames: `<definedName name="N">S!$A$1</definedName>`,
		Sheets: []xlsxtest.Sheet{{Name: "S", Dimension: "A1:C3",
			Rows: `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><v>2</v></c></row>` +
				`<row r="3"><c r="B3"><f>A1*2</f><v>2</v></c><c r="C3"><f>A2+1</f><v>3</v></c></row>`}},
	}
}

// TestRefErrorOverwritten holds ruling C15: a ref-error hazard is
// reported only if the output still holds the #REF! the shift wrote. A
// later cell.set (a value, a clean formula, or a formula with a #REF!
// the agent typed), range.set or range.clear over the cell drops it,
// as name.set does for a name; formatting the cell keeps it; untouched,
// it is reported at its output address. A conditional format, validation or
// x14 formula of the sheet that holds a #REF! keeps every hazard on the
// sheet: it may share the id, and cannot be told apart (conservative).
func TestRefErrorOverwritten(t *testing.T) {
	del := &ops.RowDelete{At: ops.AtRows("S!1:1")}
	cases := []struct {
		name string
		then []ops.Spec
		want []string // the ref-error ids, in order
		cf   bool     // S has a conditional format on D5 reading $A$1
	}{
		{name: "untouched", want: []string{"S!B2", "name:N"}},
		{name: "moved by a later insert",
			then: []ops.Spec{&ops.RowInsert{At: ops.AtRows("S!1:1"), Position: "before"}},
			want: []string{"S!B3", "name:N"}},
		{name: "cell set to a value",
			then: []ops.Spec{&ops.CellSet{At: ops.AtCell("S!B2"), Value: ops.Num(5)}},
			want: []string{"name:N"}},
		{name: "cell set to a clean formula",
			then: []ops.Spec{&ops.CellSet{At: ops.AtCell("S!B2"), Value: ops.Fx("=1+1")}},
			want: []string{"name:N"}},
		{name: "cell set to a formula the agent wrote a #REF! in",
			then: []ops.Spec{&ops.CellSet{At: ops.AtCell("S!B2"), Value: ops.Fx("=#REF!+1")}},
			want: []string{"name:N"}},
		{name: "range set over it",
			then: []ops.Spec{&ops.RangeSet{At: ops.AtRange("S!A2:B2"), Values: ops.Grid{{ops.Num(1), ops.Str("x")}}}},
			want: []string{"name:N"}},
		{name: "range cleared over it",
			then: []ops.Spec{&ops.RangeClear{At: ops.AtRange("S!A1:C5")}},
			want: []string{"name:N"}},
		{name: "cell formatted",
			then: []ops.Spec{&ops.RangeFormat{At: ops.AtRange("S!B2"), Bold: ops.Ptr(true)}},
			want: []string{"S!B2", "name:N"}},
		{name: "another cell set",
			then: []ops.Spec{&ops.CellSet{At: ops.AtCell("S!C2"), Value: ops.Num(5)}},
			want: []string{"S!B2", "name:N"}},
		{name: "name set",
			then: []ops.Spec{&ops.NameSet{At: ops.AtName("name:N"), RefersTo: "=S!$A$1"}},
			want: []string{"S!B2"}},
		{name: "name set to a #REF! the agent wrote",
			then: []ops.Spec{&ops.NameSet{At: ops.AtName("name:N"), RefersTo: "=#REF!"}},
			want: []string{"S!B2"}},
		{name: "renamed, then set",
			then: []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:S"), Name: "T"}, &ops.CellSet{At: ops.AtCell("T!B2"), Value: ops.Num(5)}},
			want: []string{"name:N"}},
		{name: "renamed",
			then: []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:S"), Name: "T"}},
			want: []string{"T!B2", "name:N"}},
		{name: "a conditional format on the sheet holds a #REF! too",
			cf:   true,
			then: []ops.Spec{&ops.CellSet{At: ops.AtCell("S!B2"), Value: ops.Fx("=#REF!+1")}},
			want: []string{"S!B2", "S!D4", "name:N"}},
		{name: "a conditional format holds a #REF!, the cell set to a value",
			cf:   true,
			then: []ops.Spec{&ops.CellSet{At: ops.AtCell("S!B2"), Value: ops.Num(5)}},
			want: []string{"S!B2", "S!D4", "name:N"}},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				for _, dry := range []bool{false, true} {
					b := refBook()
					if c.cf {
						b.Sheets[0].Tail = `<conditionalFormatting sqref="D5"><cfRule type="expression" dxfId="0" priority="1"><formula>$A$1&gt;0</formula></cfRule></conditionalFormatting>`
					}
					in, _ := hlWrite(t, b)
					res, err := Run(in, ops.NewPlan(append([]ops.Spec{del}, c.then...)...), Options{Out: in + ".out.xlsx", DryRun: dry})
					if err != nil {
						t.Fatal(err)
					}
					got := []string{}
					for _, h := range res.Hazards {
						if h.Kind == "ref-error" {
							got = append(got, h.ID)
						}
					}
					if !slices.Equal(got, c.want) {
						t.Errorf("dry run %v: ref-error ids %q, want %q (hazards %v)", dry, got, c.want, hazardKinds(res.Hazards))
					}
				}
			})
		})
	}
}

// hazardKinds lists hazards as kind:id, for messages.
func hazardKinds(hs []plan.Hazard) string {
	var b strings.Builder
	for _, h := range hs {
		b.WriteString(h.Kind + ":" + h.ID + " ")
	}
	return b.String()
}
