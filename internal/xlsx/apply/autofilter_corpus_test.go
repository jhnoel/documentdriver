package apply

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// TestAutoFilterCorpus: on every corpus workbook,
//
//   - every filter read shows is sent back as range.set_auto_filter (its
//     criteria included) in one plan, which writes nothing;
//   - a filter is set on A1:C10 of the first sheet: it reads back, the
//     sheet's _xlnm._FilterDatabase name reads back as its range, and
//     only that sheet and the workbook part change; or it is refused
//     with a documented code (a filter with criteria there, a table);
//   - every filter is removed in one plan of range.delete_auto_filter per
//     sheet: read then shows none, or the plan is refused for a filter
//     with criteria (each such sheet is then removed alone, and the
//     others must go);
//   - a workbook with a filter or a name-only sheet runs the law suite.
//
// It logs the counts.
func TestAutoFilterCorpus(t *testing.T) {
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
		parts, cells, order, err := lawSheetReads(f.Path)
		if err != nil {
			(*r)["unreadable"]++
			return
		}
		var back []ops.Spec
		var filtered []string
		for _, name := range order {
			if e := cells[name].AutoFilter; e != nil {
				(*r)["filters read"]++
				if len(e.Columns) > 0 {
					(*r)["filters read with criteria shown"]++
				}
				back = append(back, sendBackAutoFilter(*e))
				filtered = append(filtered, name)
			}
			for _, n := range cells[name].Notes {
				if n.Kind == model.NoteAutoFilter {
					(*r)["note: "+n.Reason]++
				}
			}
		}
		if len(back) > 0 {
			out := filepath.Join(t.TempDir(), "same.xlsx")
			got, err := Run(f.Path, ops.NewPlan(back...), Options{Out: out})
			switch {
			case err != nil:
				t.Errorf("identity plan of %d filters: %v", len(back), err)
			case got.Saved != "" || len(got.Parts) != 0:
				t.Errorf("identity plan of %d filters wrote %v", len(back), got.Parts)
			default:
				(*r)["filters sent back as no-ops"] += len(back)
			}
		}

		corpusSetFilter(t, f.Path, data, wb.Sheets[0].Name, parts, r)
		corpusDeleteFilters(t, f.Path, filtered, r)

		fdb, err := lawFilterDatabases(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		if len(filtered) > 0 || len(fdb) > 0 {
			var rep laws.Report
			lawAutoFiltersFor(t, f.Path).Check(t, f.Path, 93, &rep)
			(*r)["laws targets"] += rep.Targets
			(*r)["laws inverse read back"] += rep.InverseOK
			(*r)["laws inverse refused"] += rep.InverseRefused
			(*r)["laws sequence pairs"] += rep.SequencePairs
			(*r)["laws atomic plans"] += rep.AtomicPlans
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
	if total["filters sent back as no-ops"] == 0 || total["set ok"] == 0 || total["delete ok"] == 0 {
		t.Error("the corpus exercised no filter")
	}
}

// corpusSetFilter sets a filter on A1:C10 of sheet sh of the workbook at
// path (data its bytes, parts its sheets' part names) and checks what
// TestAutoFilterCorpus says, counting into r.
func corpusSetFilter(t *testing.T, path string, data []byte, sh string, parts map[string]string, r *map[string]int) {
	t.Helper()
	at := model.Area(sh, 1, 1, 10, 3)
	out := filepath.Join(t.TempDir(), "set.xlsx")
	got, err := Run(path, ops.NewPlan(&ops.RangeSetAutoFilter{At: ops.AtRange(at)}), Options{Out: out})
	if err != nil {
		var e *cli.Error
		if !errors.As(err, &e) || !corpusRefusals[e.Code] {
			t.Errorf("set: %v", err)
			(*r)["set BUG"]++
			return
		}
		t.Logf("set refused: %s: %s (%s)", e.Code, e.Message, e.Detail)
		(*r)["set "+e.Code+": "+classify(e)]++
		return
	}
	(*r)["set ok"]++
	if got.Saved == "" {
		(*r)["set ok: already there"]++
		return
	}
	written, err := os.ReadFile(out) //nolint:gosec // test output
	if err != nil {
		t.Fatal(err)
	}
	if zipReadable(data) {
		checkUntouched(t, data, written, got.Parts)
	}
	// The sheet and the workbook part (its defined names) change.
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	w, err := edit.New(pkg)
	if err != nil {
		t.Fatal(err)
	}
	for _, p := range got.Parts {
		if k := opc.PartKey(p); k != opc.PartKey(parts[sh]) && k != opc.PartKey(w.WorkbookPart()) {
			t.Errorf("set changed %s (sheet %s)", p, parts[sh])
		}
	}
	if l, _ := autoFilterOf(t, written, model.SheetID(sh)); l != `{"at":"`+at+`"}` {
		t.Errorf("set reads back %s", l)
	}
	wb, err := read.Workbook(written, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	want := "=" + ops.FilterDatabaseText(sh, sheet.Box{R1: 1, C1: 1, R2: 10, C2: 3})
	found := false
	for _, n := range wb.Names {
		found = found || (n.Name == "_xlnm._FilterDatabase" && n.Scope == model.SheetID(sh) && n.RefersTo == want)
	}
	if !found {
		t.Errorf("no _xlnm._FilterDatabase %s for %s: %+v", want, sh, wb.Names)
	}
}

// corpusDeleteFilters removes the filters of sheets of the workbook at
// path, all in one plan, and checks that none reads back; a plan
// refused for a filter with criteria is retried sheet by sheet, each
// refused only for its own criteria.
func corpusDeleteFilters(t *testing.T, path string, sheets []string, r *map[string]int) {
	t.Helper()
	if len(sheets) == 0 {
		return
	}
	del := func(names []string) (string, error) {
		var specs []ops.Spec
		for _, n := range names {
			specs = append(specs, &ops.RangeDeleteAutoFilter{At: ops.AtText(model.SheetID(n))})
		}
		out := filepath.Join(t.TempDir(), "del.xlsx")
		_, err := Run(path, ops.NewPlan(specs...), Options{Out: out})
		return out, err
	}
	check := func(out string, names []string) {
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		for _, n := range names {
			if l, _ := autoFilterOf(t, written, model.SheetID(n)); l != "null" {
				t.Errorf("%s: a removed filter reads back %s", n, l)
			}
			(*r)["delete ok"]++
		}
	}
	out, err := del(sheets)
	if err == nil {
		check(out, sheets)
		return
	}
	if !lawAutoFilterRefused(err) {
		t.Errorf("delete: %v", err)
		return
	}
	for _, n := range sheets {
		out, err := del([]string{n})
		switch {
		case err == nil:
			check(out, []string{n})
		case lawAutoFilterRefused(err):
			(*r)["delete refused: criteria"]++
		default:
			t.Errorf("delete %s: %v", n, err)
		}
	}
}
