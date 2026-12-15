package apply

import (
	"errors"
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestDeletedAsResolved holds ruling C20 (and R1): deleted lists a
// sheet, table or name address only when a plan could no longer use it,
// and xlsx plans resolve those addresses ignoring case. A case-only
// rename, a rename followed by a sheet made under the old name in
// another case, and a delete followed by an add in another case leave
// the address out of deleted; a sheet-scoped name's address follows its
// sheet the same way. A sheet, or a name, the plan made (sheet.duplicate
// included) and then deleted is not listed: the input never had it.
// Each row also asks the resolver itself (resolvedAddresses): every
// input address deleted leaves out resolves in the output, and every one
// it lists does not.
func TestDeletedAsResolved(t *testing.T) {
	// noTable is r1Book without Side's table: sheet.duplicate refuses a
	// sheet that holds one.
	noTable := func() xlsxtest.Book {
		b := r1Book()
		b.Sheets[len(b.Sheets)-1].Tables = nil
		return b
	}
	side := &ops.NameScope{Raw: "sheet:SIDE", Sheet: "SIDE"}
	cases := []struct {
		name    string
		book    func() xlsxtest.Book
		specs   []ops.Spec
		deleted []string
		changed []string // ids changed must hold
		noOp    bool     // parts []
	}{
		{name: "sheet renamed in case only",
			specs:   []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "side"}},
			deleted: []string{}, changed: []string{"sheet:side", "name:side!Loc"}},
		{name: "sheet renamed",
			specs:   []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"}},
			deleted: []string{"sheet:Side", "name:Side!Loc"}, changed: []string{"sheet:Final", "name:Final!Loc"}},
		{name: "sheet renamed, another made under the old name in another case",
			specs: []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"}, &ops.SheetAdd{Name: "side"}},
			// The new sheet has no Loc: name:Side!Loc no longer resolves.
			deleted: []string{"name:Side!Loc"}, changed: []string{"sheet:Final", "name:Final!Loc", "sheet:side"}},
		{name: "sheet deleted, made again in another case",
			specs:   []ops.Spec{&ops.SheetDelete{At: ops.AtSheet("sheet:Side")}, &ops.SheetAdd{Name: "side"}},
			deleted: []string{"table:TS", "name:Side!Loc"}, changed: []string{"sheet:side"}},
		{name: "sheet renamed in case only and back",
			specs:   []ops.Spec{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "side"}, &ops.SheetRename{At: ops.AtSheet("sheet:side"), Name: "Side"}},
			deleted: []string{}, changed: []string{}, noOp: true},
		{name: "table deleted, made again in another case",
			specs:   []ops.Spec{&ops.TableDelete{At: ops.AtTable("table:T3")}, &ops.TableAdd{At: ops.AtRange("Third!A1:A2"), Name: "t3", Style: ops.Ptr("TableStyleMedium2")}},
			deleted: []string{}, changed: []string{"table:t3"}},
		{name: "workbook name deleted, made again in another case",
			specs:   []ops.Spec{&ops.NameDelete{At: ops.AtName("name:Rate")}, &ops.NameAdd{Name: "RATE", RefersTo: "=0.2"}},
			deleted: []string{}, changed: []string{"name:RATE"}},
		{name: "sheet name deleted, made again with its scope in another case",
			specs:   []ops.Spec{&ops.NameDelete{At: ops.AtName("name:Side!Loc")}, &ops.NameAdd{Name: "LOC", RefersTo: "=Side!$A$1", Scope: side}},
			deleted: []string{}, changed: []string{"name:Side!LOC"}},
		{name: "sheet duplicated, copy deleted", book: noTable,
			specs:   []ops.Spec{&ops.SheetDuplicate{At: ops.AtSheet("sheet:Side"), Name: "Copy"}, &ops.SheetDelete{At: ops.AtSheet("sheet:Copy")}},
			deleted: []string{}},
		{name: "sheet duplicated, copy's name deleted", book: noTable,
			specs:   []ops.Spec{&ops.SheetDuplicate{At: ops.AtSheet("sheet:Side"), Name: "Copy"}, &ops.NameDelete{At: ops.AtName("name:Copy!Loc")}},
			deleted: []string{}, changed: []string{"sheet:Copy"}},
		{name: "sheet duplicated, copy renamed and deleted", book: noTable,
			specs: []ops.Spec{&ops.SheetDuplicate{At: ops.AtSheet("sheet:Side"), Name: "Copy"}, &ops.SheetRename{At: ops.AtSheet("sheet:Copy"), Name: "Copy2"},
				&ops.SheetDelete{At: ops.AtSheet("sheet:Copy2")}},
			deleted: []string{}},
		{name: "sheet duplicated, source deleted", book: noTable,
			specs:   []ops.Spec{&ops.SheetDuplicate{At: ops.AtSheet("sheet:Side"), Name: "Copy"}, &ops.SheetDelete{At: ops.AtSheet("sheet:Side")}},
			deleted: []string{"sheet:Side", "name:Side!Loc"}, changed: []string{"sheet:Copy", "name:Copy!Loc"}},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				b := r1Book()
				if c.book != nil {
					b = c.book()
				}
				// Data's dimension made true, as TestRenamedDeleted does: the
				// defective one is rewritten by any plan that touches Data.
				b.Sheets[0].Dimension = "A1:F6"
				res, in, out, err := tbRun(t, b, c.specs...)
				if err != nil {
					t.Fatal(err)
				}
				if !slices.Equal(res.Deleted, c.deleted) {
					t.Errorf("deleted %q, want %q", res.Deleted, c.deleted)
				}
				for _, id := range c.changed {
					if !slices.Contains(res.ChangedIDs, id) {
						t.Errorf("changed %q lacks %s", res.ChangedIDs, id)
					}
				}
				if c.noOp && len(res.Parts) != 0 {
					t.Errorf("wrote %v, want nothing", res.Parts)
				}
				if out == nil {
					out = in
				}
				for _, bad := range resolvedMismatches(t, in, out, res.Deleted) {
					t.Error(bad)
				}
			})
		})
	}
}

// resolvedMismatches asks the resolver of a plan run on out (a dry run
// of one op per address) about every sheet, table and name address read
// shows in in, and returns each disagreement with deleted: an address
// that resolves in out and is listed, one that does not and is left
// out, and a listed address in did not have.
func resolvedMismatches(t *testing.T, in, out []byte, deleted []string) []string {
	t.Helper()
	inputs := bookAddresses(t, in)
	path := filepath.Join(t.TempDir(), "resolve.xlsx")
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	var bad []string
	for _, id := range inputs {
		listed := slices.Contains(deleted, id)
		if r := resolves(t, path, id); r && listed {
			bad = append(bad, "deleted lists "+id+", which a plan still resolves")
		} else if !r && !listed {
			bad = append(bad, "deleted leaves out "+id+", which a plan no longer resolves")
		}
	}
	for _, d := range deleted {
		if ref, err := model.ParseRef(d); err == nil && (ref.Kind == model.RefSheet || ref.Kind == model.RefTable || ref.Kind == model.RefName) && !slices.Contains(inputs, d) {
			bad = append(bad, "deleted lists "+d+", which the input did not have")
		}
	}
	return bad
}

// bookAddresses returns the sheet, table and name addresses read shows
// in data, as read spells them.
func bookAddresses(t *testing.T, data []byte) []string {
	t.Helper()
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	var out []string
	for _, s := range wb.Sheets {
		out = append(out, s.ID)
	}
	for _, tb := range wb.Tables {
		out = append(out, model.TableID(tb.Name))
	}
	for _, n := range wb.Names {
		switch {
		case n.Scope == "workbook":
			out = append(out, model.NameID("", n.Name))
		case n.Scope != "":
			ref, err := model.ParseRef(n.Scope)
			if err != nil {
				t.Fatal(err)
			}
			out = append(out, model.NameID(ref.Sheet, n.Name))
		}
	}
	return out
}

// resolves reports whether a plan run on the workbook at path resolves
// the sheet, table or name address id: a dry run of an op that targets
// it (range.clear of the sheet's A1, table.delete, name.set) is not
// refused as not_found.
func resolves(t *testing.T, path, id string) bool {
	t.Helper()
	ref, err := model.ParseRef(id)
	if err != nil {
		t.Fatal(err)
	}
	var spec ops.Spec
	switch ref.Kind {
	case model.RefSheet:
		spec = &ops.RangeClear{At: ops.AtRange(model.Cell(ref.Sheet, 1, 1))}
	case model.RefTable:
		spec = &ops.TableDelete{At: ops.AtTable(id)}
	case model.RefName:
		spec = &ops.NameSet{At: ops.AtName(id), RefersTo: "=1"}
	default:
		t.Fatalf("%s is not a sheet, table or name address", id)
	}
	_, err = Run(path, ops.NewPlan(spec), Options{DryRun: true})
	var one *cli.Error
	var many cli.Errors
	switch {
	case err == nil:
		return true
	case errors.As(err, &one):
		return one.Code != cli.CodeNotFound
	case errors.As(err, &many):
		return !slices.ContainsFunc(many, func(e *cli.Error) bool { return e.Code == cli.CodeNotFound })
	}
	t.Fatalf("%s: %v", id, err)
	return false
}
