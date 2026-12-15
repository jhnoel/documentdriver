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
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// prefixedSheet returns the name of the first worksheet of the workbook
// data whose SpreadsheetML uses a prefix for the main namespace (x:c),
// or "" when it has none or does not open.
func prefixedSheet(data []byte) string {
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		return ""
	}
	defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	w, err := edit.New(pkg)
	if err != nil {
		return ""
	}
	for _, r := range w.Sheets() {
		s, err := w.Sheet(r.Name)
		if err == nil && s.Prefix() != "" {
			return r.Name
		}
	}
	return ""
}

// TestPrefixReplaceCorpus (hunt 8 X1): on every corpus workbook with a
// worksheet in prefixed SpreadsheetML, on that sheet's cell AZ900 (past
// the used range of the corpus files), text.replace after cell.set,
// after range.set, and twice after cell.set. Each plan applies, and read
// shows the replaced text, or is refused with a contract code a broken
// file or the op's rule explains; never internal. It logs the outcomes
// and fails when the corpus holds no prefixed workbook.
func TestPrefixReplaceCorpus(t *testing.T) {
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
		sh := prefixedSheet(data)
		if sh == "" {
			(*r)["no prefixed sheet"]++
			return
		}
		(*r)["prefixed workbooks"]++
		at := model.Cell(sh, 900, 52)
		repl := func(sel, with string) *ops.TextReplace {
			return &ops.TextReplace{At: ops.AtText(at), Select: sel, With: with}
		}
		for _, tc := range []struct {
			name string
			plan *ops.Plan
			want string
		}{
			{"cell.set+text.replace", ops.NewPlan(&ops.CellSet{At: ops.AtCell(at), Value: ops.Str("Merged x")}, repl("Merged", "Z")), `"Z x"`},
			{"range.set+text.replace", ops.NewPlan(&ops.RangeSet{At: ops.AtRange(model.Area(sh, 900, 52, 901, 52)),
				Values: ops.Grid{{ops.Str("Merged y")}, {ops.Str("Merged w")}}}, repl("Merged", "Z")), `"Z y"`},
			{"cell.set+text.replace twice", ops.NewPlan(&ops.CellSet{At: ops.AtCell(at), Value: ops.Str("Merged x")}, repl("Merged", "Z"), repl("Z", "Y")), `"Y x"`},
		} {
			out := filepath.Join(t.TempDir(), "out.xlsx")
			_, err := Run(f.Path, tc.plan, Options{Out: out})
			if err != nil {
				var e *cli.Error
				if !errors.As(err, &e) || !corpusRefusals[e.Code] {
					t.Errorf("%s: %v", tc.name, err)
					(*r)[tc.name+" BUG"]++
					continue
				}
				(*r)[tc.name+" "+e.Code+": "+classify(e)]++
				continue
			}
			written, err := os.ReadFile(out) //nolint:gosec // test output
			if err != nil {
				t.Fatal(err)
			}
			c, err := read.Cells(written, read.CellsRequest{Range: model.Rows(sh, 900, 900)}, read.Options{})
			if err != nil {
				t.Errorf("%s: read back: %v", tc.name, err)
				continue
			}
			b, err := cli.Marshal(c.Cells)
			if err != nil {
				t.Fatal(err)
			}
			if want := `"AZ900":` + tc.want; !strings.Contains(string(b), want) {
				t.Errorf("%s: read shows %s, want %s", tc.name, b, want)
				continue
			}
			(*r)[tc.name+" ok"]++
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
	if total["prefixed workbooks"] == 0 {
		t.Error("the corpus holds no workbook with a prefixed worksheet")
	}
}
