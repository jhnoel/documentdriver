package apply

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// movebackSweepSheets bounds how many sheets of one workbook the sweep
// moves (the first, in read's order).
const movebackSweepSheets = 3

// TestMovedBackSweepCorpus runs two net-nothing plans on each of the
// first movebackSweepSheets sheets of every workbook of XLSX_CORPUS
// (rulings R2) through ParsePlan and Run with the real gate: row 1
// inserted before and deleted, and column A inserted before and
// deleted. A plan that writes nothing must not report stale-values;
// one that writes while read, at its fullest, shows the input fails,
// with the parts it wrote and where each first differs (values_stale,
// which the write itself sets, does not count as a difference). Refusals must
// be contract codes. It logs the outcomes by kind.
func TestMovedBackSweepCorpus(t *testing.T) {
	dir := os.Getenv("XLSX_CORPUS")
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	res := corpustest.Run(t, corpustest.Files(xlsxFiles(dir), dir), func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		data, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		wb, err := read.Workbook(data, read.Options{})
		if err != nil {
			(*r)["no summary"]++
			return
		}
		shown := ""
		for i, s := range wb.Sheets {
			if i == movebackSweepSheets {
				(*r)["sheets past the cap, not swept"] += len(wb.Sheets) - i
				break
			}
			for _, kind := range []string{"row", "column"} {
				pre := formula.SheetPrefix(s.Name, "")
				at, ins, del := pre+"1:1", "row.insert", "row.delete"
				if kind == "column" {
					at, ins, del = pre+"A:A", "column.insert", "column.delete"
				}
				plan := `{"ops":[{"op":"` + ins + `","at":` + q(at) + `,"position":"before"},{"op":"` + del + `","at":` + q(at) + `}]}`
				movebackOne(t, f.Path, data, plan, kind, *r, &shown)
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
		t.Logf("%-70s %d", k, total[k])
	}
}

// movebackOne applies plan to the workbook at path (bytes data) and
// counts its outcome under kind in r; shown is read's view of the
// input, made on first use.
func movebackOne(t *testing.T, path string, data []byte, plan, kind string, r map[string]int, shown *string) {
	t.Helper()
	r[kind+": plans"]++
	p, errs := ops.ParsePlan([]byte(plan))
	if len(errs) > 0 {
		r[kind+": plan refused "+errs[0].Code]++
		return
	}
	out := filepath.Join(t.TempDir(), "out.xlsx")
	got, err := Run(path, p, Options{Out: out})
	if err != nil {
		var e *cli.Error
		if !errors.As(err, &e) || !corpusRefusals[e.Code] {
			t.Errorf("%s: %v", plan, err)
			r["BUG"]++
			return
		}
		r[kind+": refused "+e.Code+": "+classify(e)]++
		return
	}
	if got.Saved == "" && len(got.Parts) == 0 {
		r[kind+": nothing written"]++
		if staleOf(got) || len(got.ChangedIDs) > 0 || len(got.Deleted) > 0 {
			t.Errorf("%s: nothing written, but stale-values %v, changed %q, deleted %q", plan, staleOf(got), got.ChangedIDs, got.Deleted)
		}
		return
	}
	written, err := os.ReadFile(out) //nolint:gosec // test output
	if err != nil {
		t.Fatal(err)
	}
	if *shown == "" {
		*shown = strings.Replace(readAll(t, data), `"values_stale":true,`, "", 1)
	}
	// values_stale is the write's own mark (fullCalcOnLoad): a plan that
	// differs from the input only in it is a net nothing that wrote.
	if now := strings.Replace(readAll(t, written), `"values_stale":true,`, "", 1); now != *shown {
		why := "unexplained"
		if len(got.Deleted) > 0 {
			// The insert pushed the last rows or columns (content, a
			// cols run or a row reaching row 1048576 or column XFD) past
			// the grid (ruling C7); the delete cannot bring them back.
			why = "the insert pushed content off the grid"
		}
		r[kind+": wrote, read differs ("+why+")"]++
		t.Logf("%s: read differs (%s); deleted %q; read %s; parts %v%s", plan, why, got.Deleted, firstDiff(*shown, now), got.Parts, firstDiffs(t, data, written, got.Parts))
		return
	}
	if why := lostByInsert(t, data, written, got.Parts); why != "" {
		r[kind+": wrote, read the same ("+why+")"]++
		return
	}
	r["BUG "+kind+": wrote, read the same"]++
	t.Errorf("%s: read shows the input, but it wrote %v%s", plan, got.Parts, firstDiffs(t, data, written, got.Parts))
}

// lostByInsert says what the insert of a moved-back plan lost that its
// delete cannot bring back and read does not show, in the worksheets of
// parts ("" when it finds nothing): a cols run or a row that reaches
// column XFD or row 1048576 (the insert cuts it at the grid's edge), or
// a merge of one cell (the shift drops it; pre-existing). Each is
// counted in the raw bytes of the input and the output, which is
// enough to tell the sweep's two kinds of loss apart.
func lostByInsert(t *testing.T, in, out []byte, parts []string) string {
	t.Helper()
	a, err := xlsxtest.Parts(in)
	if err != nil {
		t.Fatal(err)
	}
	b, err := xlsxtest.Parts(out)
	if err != nil {
		t.Fatal(err)
	}
	why := ""
	for _, p := range parts {
		if !strings.HasPrefix(p, "/xl/worksheets/") {
			continue
		}
		x, y := string(a[p[1:]]), string(b[p[1:]])
		lost := func(marks ...string) bool {
			for _, m := range marks {
				if strings.Count(x, m) > strings.Count(y, m) {
					return true
				}
			}
			return false
		}
		switch {
		case lost(`max="16384"`, `r="1048576"`, `1048576"`, `r="XFD`):
			why = "the insert cut what reaches the grid's edge"
		case lost("<mergeCell ", ":mergeCell "):
			why = "the shift dropped a merge of one cell (pre-existing)"
		default:
			return ""
		}
	}
	return why
}

// firstDiffs describes, for each part of parts, where the packages in
// and out first differ: the part's name and a little of each side.
func firstDiffs(t *testing.T, in, out []byte, parts []string) string {
	t.Helper()
	a, err := xlsxtest.Parts(in)
	if err != nil {
		t.Fatal(err)
	}
	b, err := xlsxtest.Parts(out)
	if err != nil {
		t.Fatal(err)
	}
	s := ""
	for _, p := range parts {
		s += "\n  " + p + ": " + firstDiff(string(a[p[1:]]), string(b[p[1:]]))
	}
	return s
}

// firstDiff shows where x and y first differ: a little of each side.
func firstDiff(x, y string) string {
	i := 0
	for i < len(x) && i < len(y) && x[i] == y[i] {
		i++
	}
	lo := max(i-60, 0)
	return "in " + q(x[lo:min(len(x), i+100)]) + "\n    out " + q(y[lo:min(len(y), i+100)])
}
