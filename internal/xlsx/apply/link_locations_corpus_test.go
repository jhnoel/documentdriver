package apply

import (
	"errors"
	"maps"
	"os"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// TestLinkLocationsCorpus holds R1 for hyperlink locations on every
// corpus workbook with a cell hyperlink whose location is on another
// sheet: linkPlans (that sheet renamed, renamed there and back, and
// there and back beside a cell) each agree with read (resultMismatches),
// and the ranges changed lists, other than the plan's own cell, are
// exactly the ranges of the links read shows differently
// (linkDifferences). It logs the counts.
func TestLinkLocationsCorpus(t *testing.T) {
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
			return
		}
		cell := model.Cell(wb.Sheets[0].Name, 8, 16381) // XFA8, which no corpus sheet uses
		plans := linkPlans(data, wb, cell)
		if len(plans) == 0 {
			return
		}
		(*r)["workbooks with a link to another sheet"]++
		for _, p := range plans {
			got, err := Run(f.Path, ops.NewPlan(p.specs...), Options{DryRun: true})
			if err != nil {
				var ce *cli.Error
				if errors.As(err, &ce) && corpusRefusals[ce.Code] {
					(*r)[p.name+": refused "+ce.Code]++
					continue
				}
				t.Errorf("%s: %v", p.name, err)
				continue
			}
			(*r)[p.name]++
			out := got.Output
			if out == nil {
				out = data
			}
			bad := resultMismatches(t, data, out, got, specRenames(p.specs)...)
			want := linkDifferences(t, data, out, specRenames(p.specs))
			var ranges []string
			for _, id := range got.ChangedIDs {
				if ref, err := model.ParseRef(id); err == nil && ref.Kind == model.RefRange && id != cell {
					ranges = append(ranges, id)
				}
			}
			slices.Sort(ranges)
			if !slices.Equal(ranges, want) {
				bad = append(bad, "changed ranges "+strings.Join(ranges, " ")+", links read differently at "+strings.Join(want, " "))
			}
			(*r)["links listed"] += len(ranges)
			if len(bad) > 0 {
				(*r)["mismatched"]++
				t.Errorf("%s: %s", p.name, strings.Join(bad, "; "))
			}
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
		t.Logf("%-60s %d", k, total[k])
	}
	if total["linked sheet rename"] == 0 {
		t.Error("the corpus exercised no link to another sheet")
	}
}

// linkDifferences returns, sorted, the addresses (as the output's read
// shows them) of the hyperlinks of out that read shows differently from
// in at the same address of the same sheet (renames followed), and of
// those in has that out does not show there, for a plan that shifts no
// row or column.
func linkDifferences(t *testing.T, in, out []byte, renames [][2]string) []string {
	t.Helper()
	pre, post := readSheetLinks(t, in), readSheetLinks(t, out)
	names := map[string]string{}
	wb, err := read.Workbook(out, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	for _, s := range wb.Sheets {
		names[casefold.Simple(s.Name)] = s.Name
	}
	now := map[string]string{}
	for k := range pre {
		now[k] = k
	}
	for _, rn := range renames {
		from, to := casefold.Simple(rn[0]), casefold.Simple(rn[1])
		for k, v := range now {
			if v == from {
				now[k] = to
			}
		}
	}
	var diff []string
	for k, v := range now {
		links, ok := post[v]
		if !ok {
			continue
		}
		for at, was := range pre[k] {
			if links[at] != was {
				diff = append(diff, formula.SheetPrefix(names[v], "")+at)
			}
		}
		for at := range links {
			if _, had := pre[k][at]; !had {
				diff = append(diff, formula.SheetPrefix(names[v], "")+at)
			}
		}
	}
	slices.Sort(diff)
	return diff
}

// specRenames are the sheet renames among specs ([old, new], in order),
// for linkDifferences.
func specRenames(specs []ops.Spec) [][2]string {
	var out [][2]string
	for _, s := range specs {
		if r, ok := s.(*ops.SheetRename); ok {
			out = append(out, [2]string{r.At.Name, r.Name})
		}
	}
	return out
}
