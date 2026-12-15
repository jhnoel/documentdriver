package apply

import (
	"cmp"
	"errors"
	"fmt"
	"hash/fnv"
	"maps"
	"os"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// The result is a function of the input and the output (rulings R1,
// A1, A2): deleted is every sheet, table and name address that resolved
// in the input and does not in the output; changed lists every table
// and name read shows differently or newly, and every new sheet. The
// helper below derives these sets from read alone and compares them
// with what apply reported. Rows and columns are positions and are not
// judged here (origins maps them; TestDeletedInputOnly holds them).

// bookUnits is what read's workbook summary shows of one workbook, for
// the result check: each sheet, table and name by resultKey, with the
// JSON of its entry (sheets: their address).
type bookUnits map[string]string

// resultKey is the key a sheet, table or name address is compared by:
// its kind and the simple case folds of its sheet and name, so two
// spellings of one unit (case, quoting) are one key. ok is false for
// any other address.
func resultKey(id string) (key string, kind model.RefKind, ok bool) {
	ref, err := model.ParseRef(id)
	if err != nil {
		return "", 0, false
	}
	switch ref.Kind {
	case model.RefSheet, model.RefTable, model.RefName:
		return fmt.Sprintf("%d|%s|%s", ref.Kind, casefold.Simple(ref.Sheet), casefold.Simple(ref.Name)), ref.Kind, true
	}
	return "", 0, false
}

// readBookUnits reads data's workbook summary as bookUnits.
func readBookUnits(t *testing.T, data []byte) bookUnits {
	t.Helper()
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	u := bookUnits{}
	put := func(id string, v any) {
		k, _, ok := resultKey(id)
		if !ok {
			t.Fatalf("read shows %s, which is not a sheet, table or name address", id)
		}
		b, err := cli.Marshal(v)
		if err != nil {
			t.Fatal(err)
		}
		u[k] = string(b)
	}
	for _, s := range wb.Sheets {
		put(s.ID, s.ID)
	}
	for _, tb := range wb.Tables {
		put(model.TableID(tb.Name), tb)
	}
	for _, n := range wb.Names {
		switch {
		case n.Scope == "workbook":
			put(model.NameID("", n.Name), n)
		case n.Scope != "":
			ref, err := model.ParseRef(n.Scope)
			if err != nil {
				t.Fatal(err)
			}
			put(model.NameID(ref.Sheet, n.Name), n)
		}
	}
	return u
}

// resultMismatches compares a result built with ChangedIDs against the
// input and output workbooks and returns each disagreement: a sheet,
// table or name of the input that does not resolve in the output and
// that deleted leaves out, or one deleted lists that resolved in the
// input or still resolves; one listed twice; a table or name read shows
// newly or differently that changed leaves out, or one changed lists
// that reads the same; a new sheet changed leaves out; and a hazard
// whose id does not resolve in the output, or a dangling link the
// output has that hazards leave out (hazardMismatches); and a
// hyperlink read shows differently that changed leaves out
// (linkMismatches, following the sheet renames given, [old, new] in plan order).
//
// Addresses are compared folded (resultKey), as plans resolve them
// (ruling C20): a sheet renamed in case only still resolves, so neither
// it nor the names scoped to it are deleted.
func resultMismatches(t *testing.T, in, out []byte, res *Result, renames ...[2]string) []string {
	t.Helper()
	pre, post := readBookUnits(t, in), readBookUnits(t, out)
	var bad []string
	listed := map[string]bool{}
	for _, d := range res.Deleted {
		k, _, ok := resultKey(d)
		if !ok {
			continue
		}
		if listed[k] {
			bad = append(bad, "deleted twice: "+d)
		}
		listed[k] = true
		if _, had := pre[k]; !had {
			bad = append(bad, "deleted lists what the input did not have: "+d)
		}
		if _, has := post[k]; has {
			bad = append(bad, "deleted lists what still resolves: "+d)
		}
	}
	for k := range pre {
		if _, has := post[k]; !has && !listed[k] {
			bad = append(bad, "deleted leaves out "+k)
		}
	}
	changed := map[string]bool{}
	for _, id := range res.ChangedIDs {
		k, kind, ok := resultKey(id)
		if !ok {
			continue
		}
		changed[k] = true
		if kind == model.RefSheet {
			continue // a sheet's formulas_adjusted is not in read's summary
		}
		if was, had := pre[k]; had && was == post[k] {
			bad = append(bad, "changed lists what reads the same: "+id)
		}
		if _, has := post[k]; !has {
			bad = append(bad, "changed lists what does not resolve: "+id)
		}
	}
	for k, v := range post {
		if was, had := pre[k]; (!had || was != v) && !changed[k] {
			bad = append(bad, "changed leaves out "+k)
		}
	}
	bad = append(bad, hazardMismatches(t, in, out, res)...)
	bad = append(bad, linkMismatches(t, in, out, res, renames)...)
	slices.Sort(bad)
	return bad
}

// resultPlan is one plan of the result sweep.
type resultPlan struct {
	name  string
	specs []ops.Spec
}

// resultPlans returns the sweep's plans for the workbook data: on its
// first worksheet with a used range (s), a sheet, a table, a name, a
// hyperlink, a validation and a conditional format each added, added
// and deleted, and (where the workbook has one) an input one deleted
// and deleted then made again as read shows it. The sheet of a sheet-scoped
// name renamed (ruling C14). New cells, links,
// validations and formats go in column XFA, which no corpus sheet uses.
// Then structuralPlans (rulings C7, C10, C12), then linkPlans
// (R1 for hyperlink locations; cell, at XFA8).
func resultPlans(t *testing.T, data []byte) []resultPlan {
	t.Helper()
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		return nil
	}
	var s string
	var cells *read.CellsResult
	for _, e := range wb.Sheets {
		c, err := read.Cells(data, read.CellsRequest{Sheet: e.ID, Limit: 1}, read.Options{})
		if err == nil && c.UsedRange != "" {
			s, cells = e.Name, c
			break
		}
	}
	if s == "" {
		return nil
	}
	const col = 16381 // XFA
	at := func(row int) string { return model.Cell(s, row, col) }
	var out []resultPlan
	add := func(name string, specs ...ops.Spec) { out = append(out, resultPlan{name, specs}) }
	both := func(name string, made ops.Spec, gone ops.Spec) {
		add(name+" add", made)
		add(name+" add, delete", made, gone)
	}
	again := func(name string, gone, made ops.Spec) {
		add(name+" delete", gone)
		add(name+" delete, add", gone, made)
	}

	both("sheet", &ops.SheetAdd{Name: "DdT2"}, &ops.SheetDelete{At: ops.AtSheet(model.SheetID("DdT2"))})
	again("sheet", &ops.SheetDelete{At: ops.AtSheet(model.SheetID(s))}, &ops.SheetAdd{Name: s})

	// Ruling C20: addresses resolve ignoring case. A sheet renamed in
	// case only (and back), renamed then made again under its name in
	// another case, deleted then made again so; and a copy the plan made
	// and deleted (the input never had it).
	if o := swapCase(s); o != s {
		sid, oid := ops.AtSheet(model.SheetID(s)), ops.AtSheet(model.SheetID(o))
		add("sheet case-only rename and back", &ops.SheetRename{At: sid, Name: o}, &ops.SheetRename{At: oid, Name: s})
		add("sheet rename, add in another case", &ops.SheetRename{At: sid, Name: "DdT39"}, &ops.SheetAdd{Name: o})
		add("sheet delete, add in another case", &ops.SheetDelete{At: sid}, &ops.SheetAdd{Name: o})
	}
	copyID := ops.AtSheet(model.SheetID("DdT39Copy"))
	add("sheet duplicate, delete the copy", &ops.SheetDuplicate{At: ops.AtSheet(model.SheetID(s)), Name: "DdT39Copy"}, &ops.SheetDelete{At: copyID})
	add("sheet duplicate, rename and delete the copy", &ops.SheetDuplicate{At: ops.AtSheet(model.SheetID(s)), Name: "DdT39Copy"},
		&ops.SheetRename{At: copyID, Name: "DdT39Copy2"}, &ops.SheetDelete{At: ops.AtSheet(model.SheetID("DdT39Copy2"))})

	table := []ops.Spec{&ops.CellSet{At: ops.AtCell(at(1)), Value: ops.Str("h")}, &ops.CellSet{At: ops.AtCell(at(2)), Value: ops.Str("v")},
		&ops.TableAdd{At: ops.AtRange(model.Area(s, 1, col, 2, col)), Name: "DdT2Table"}}
	add("table add", table...)
	add("table add, delete", append(slices.Clone(table), &ops.TableDelete{At: ops.AtTable(model.TableID("DdT2Table"))})...)
	if len(wb.Tables) > 0 {
		tb := wb.Tables[0]
		again("table", &ops.TableDelete{At: ops.AtTable(model.TableID(tb.Name))}, &ops.TableAdd{At: ops.AtRange(tb.Ref), Name: tb.Name})
		if o := swapCase(tb.Name); o != tb.Name {
			add("table delete, add in another case", &ops.TableDelete{At: ops.AtTable(model.TableID(tb.Name))}, &ops.TableAdd{At: ops.AtRange(tb.Ref), Name: o})
		}
		// The sheet holding it, with its tables and sheet-scoped names (A2).
		ref, err := model.ParseRef(tb.Sheet)
		if err != nil {
			t.Fatal(err)
		}
		again("table's sheet", &ops.SheetDelete{At: ops.AtSheet(tb.Sheet)}, &ops.SheetAdd{Name: ref.Sheet})
	}

	both("name", &ops.NameAdd{Name: "DdT2Name", RefersTo: "=" + formula.SheetPrefix(s, "") + "$A$1"}, &ops.NameDelete{At: ops.AtName(model.NameID("", "DdT2Name"))})
	for _, n := range wb.Names {
		if n.Scope == "" || strings.HasPrefix(n.Name, "_xlnm.") {
			continue
		}
		id, scope := model.NameID("", n.Name), (*ops.NameScope)(nil)
		if n.Scope != "workbook" {
			ref, err := model.ParseRef(n.Scope)
			if err != nil {
				t.Fatal(err)
			}
			id, scope = model.NameID(ref.Sheet, n.Name), &ops.NameScope{Raw: n.Scope, Sheet: ref.Sheet}
		}
		again("name", &ops.NameDelete{At: ops.AtName(id)}, &ops.NameAdd{Name: n.Name, RefersTo: n.RefersTo, Scope: scope})
		if o := swapCase(n.Name); o != n.Name {
			add("name delete, add in another case", &ops.NameDelete{At: ops.AtName(id)}, &ops.NameAdd{Name: o, RefersTo: n.RefersTo, Scope: scope})
		}
		break
	}

	for _, n := range wb.Names {
		if n.Scope == "" || n.Scope == "workbook" || strings.HasPrefix(n.Name, "_xlnm.") {
			continue
		}
		add("scoped name's sheet rename", &ops.SheetRename{At: ops.AtSheet(n.Scope), Name: "DdT31Scoped"})
		if ref, err := model.ParseRef(n.Scope); err == nil && swapCase(ref.Sheet) != ref.Sheet {
			add("scoped name's sheet case-only rename", &ops.SheetRename{At: ops.AtSheet(n.Scope), Name: swapCase(ref.Sheet)})
		}
		add("scoped name's sheet duplicated, the copy's name deleted", &ops.SheetDuplicate{At: ops.AtSheet(n.Scope), Name: "DdT39Copy"},
			&ops.NameDelete{At: ops.AtName(model.NameID("DdT39Copy", n.Name))})
		break
	}

	both("hyperlink", &ops.RangeSetHyperlink{At: ops.AtRange(at(5)), URL: ops.Ptr("https://example.com/")}, &ops.RangeDeleteHyperlink{At: ops.AtRange(at(5))})
	if len(cells.Hyperlinks) > 0 {
		h := cells.Hyperlinks[0]
		again("hyperlink", &ops.RangeDeleteHyperlink{At: ops.AtRange(h.At)}, sendBack(h))
	}
	both("validation", &ops.RangeSetValidation{At: ops.AtSqref(at(6)), Type: "whole", Operator: ops.Ptr("between"), Formula1: ops.Ptr("=1"), Formula2: ops.Ptr("=9")},
		&ops.RangeDeleteValidation{At: ops.AtSqref(at(6))})
	if len(cells.Validations) > 0 {
		v := cells.Validations[0]
		again("validation", &ops.RangeDeleteValidation{At: ops.AtSqref(v.At)}, sendBackValidation(v))
	}
	both("conditional format", &ops.RangeSetConditionalFormat{At: ops.AtSqref(at(7)), Rules: []ops.CondRule{{Type: "cell_is", Operator: ops.Ptr("greater_than"), Formulas: []string{"=1"}, Dxf: &ops.CondDxf{Bold: ops.Ptr(true)}}}},
		&ops.RangeDeleteConditionalFormat{At: ops.AtSqref(at(7))})
	if len(cells.ConditionalFormats) > 0 {
		c := cells.ConditionalFormats[0]
		again("conditional format", &ops.RangeDeleteConditionalFormat{At: ops.AtSqref(c.At)}, sendBackCondFormat(c))
	}
	out = append(out, structuralPlans(wb, s)...)
	return append(out, linkPlans(data, wb, at(8))...)
}

// resultSweepFiles is the sweep's sample of the corpus: files of at most
// 1 MB in the order of the FNV-1a hash of their path, the first 15 with
// a table and more than one sheet (so the sheet holding it can go),
// then the first 15 more with a defined name, then the first others,
// 40 in all.
func resultSweepFiles(t *testing.T, dir string) []string {
	t.Helper()
	type cand struct {
		path         string
		hash         uint32
		table, named bool
	}
	var all []cand
	for _, p := range xlsxFiles(dir) {
		st, err := os.Stat(p)
		if err != nil || st.Size() > 1<<20 {
			continue
		}
		data, err := os.ReadFile(p) //nolint:gosec // G304: corpus file
		if err != nil {
			t.Fatal(err)
		}
		wb, err := read.Workbook(data, read.Options{})
		if err != nil {
			continue
		}
		h := fnv.New32a()
		h.Write([]byte(strings.TrimPrefix(p, dir)))
		named := slices.ContainsFunc(wb.Names, func(n read.NameEntry) bool { return !strings.HasPrefix(n.Name, "_xlnm.") })
		all = append(all, cand{p, h.Sum32(), len(wb.Tables) > 0 && len(wb.Sheets) > 1, named})
	}
	slices.SortFunc(all, func(a, b cand) int { return cmp.Compare(a.hash, b.hash) })
	var out []string
	taken := map[string]bool{}
	take := func(n int, want func(cand) bool) {
		for _, c := range all {
			if n == 0 {
				return
			}
			if !taken[c.path] && want(c) {
				taken[c.path] = true
				out = append(out, c.path)
				n--
			}
		}
	}
	take(15, func(c cand) bool { return c.table })
	take(15, func(c cand) bool { return c.named })
	take(40-len(out), func(cand) bool { return true })
	return out
}

// TestResultReadCorpus runs resultPlans on 40 corpus workbooks
// (resultSweepFiles) and checks each result with resultMismatches:
// every plan that is not refused with a corpus refusal code must agree
// with read of its input and output (the plan's sheet renames passed
// on), the tables and names a shift or rename moved included. After
// the row delete alone (overwriteBase) it runs overwritePlans on its
// ref-error hazards (ruling C15). It logs the counts, and the ref-error
// and dangling-link hazards checked.
func TestResultReadCorpus(t *testing.T) {
	dir := xlsxCorpus(t)
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	files := resultSweepFiles(t, dir)
	plans, refused, mismatched := 0, 0, 0
	counts := map[string]int{}
	for _, path := range files {
		name := strings.TrimPrefix(path, dir)
		data, err := os.ReadFile(path) //nolint:gosec // G304: corpus file
		if err != nil {
			t.Fatal(err)
		}
		queue := checkedPlans(resultPlans(t, data))
		for q := 0; q < len(queue); q++ {
			p := queue[q].resultPlan
			plans++
			res, err := Run(path, ops.NewPlan(p.specs...), Options{DryRun: true})
			if err != nil {
				var ce *cli.Error
				if errors.As(err, &ce) && corpusRefusals[ce.Code] {
					refused++
					counts[p.name+": refused "+ce.Code]++
					continue
				}
				t.Errorf("%s: %s: %v", name, p.name, err)
				continue
			}
			counts[p.name]++
			for _, h := range res.Hazards {
				if h.Kind == "ref-error" || h.Kind == "dangling-link" {
					counts["hazards checked: "+h.Kind]++
				}
			}
			out := res.Output
			if out == nil {
				out = data
			}
			bad := resultMismatches(t, data, out, res)
			if queue[q].check != nil {
				bad = append(bad, queue[q].check(t, res, out, counts)...)
			}
			if p.name == overwriteBase {
				queue = append(queue, overwritePlans(p.specs, res)...)
			}
			if len(bad) > 0 {
				mismatched++
				t.Errorf("%s: %s: %s", name, p.name, strings.Join(bad, "; "))
			}
		}
	}
	t.Logf("%d workbooks, %d plans: %d refused, %d mismatched", len(files), plans, refused, mismatched)
	for _, k := range slices.Sorted(maps.Keys(counts)) {
		t.Logf("  %s: %d", k, counts[k])
	}
	if len(files) < 40 {
		t.Errorf("only %d workbooks in the sample", len(files))
	}
}

// TestResultMismatchesRows runs resultMismatches on the rulings' rows
// (TestDeletedR1's plans on r1Book, and TestRenamedDeleted's renames),
// where the result must agree with read, so the helper itself is
// checked on known answers.
func TestResultMismatchesRows(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, specs := range [][]ops.Spec{
			{&ops.TableDelete{At: ops.AtTable("table:T3")}, &ops.TableAdd{At: ops.AtRange("Third!A1:A2"), Name: "T3", Style: ops.Ptr("TableStyleMedium2")}},
			{&ops.TableDelete{At: ops.AtTable("table:T3")}, &ops.TableAdd{At: ops.AtRange("Data!A1:D4"), Name: "T3"}},
			{&ops.NameDelete{At: ops.AtName("name:Rate")}, &ops.NameAdd{Name: "Rate", RefersTo: "=0.2"}},
			{&ops.SheetDelete{At: ops.AtSheet("sheet:Side")}, &ops.SheetAdd{Name: "Side"}},
			{&ops.SheetDelete{At: ops.AtSheet("sheet:Side")}},
			{&ops.TableDelete{At: ops.AtTable("table:TS")}, &ops.SheetDelete{At: ops.AtSheet("sheet:Side")}},
			{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"}},
			{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "SIDE"}},
			{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"}, &ops.SheetRename{At: ops.AtSheet("sheet:Final"), Name: "Side"}},
			{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Final"}, &ops.SheetAdd{Name: "Side"}},
			{&ops.SheetRename{At: ops.AtSheet("sheet:Side"), Name: "Gone"}, &ops.SheetDelete{At: ops.AtSheet("sheet:Gone")}},
		} {
			res, in, out, err := tbRun(t, r1Book(), specs...)
			if err != nil {
				t.Fatal(err)
			}
			if out == nil {
				out = in
			}
			if bad := resultMismatches(t, in, out, res); len(bad) > 0 {
				t.Errorf("%T...: %q", specs[0], bad)
			}
		}
	})
}
