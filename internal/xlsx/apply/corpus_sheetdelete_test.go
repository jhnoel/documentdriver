package apply

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// deleteCorpusSheets caps how many sheets of one workbook
// TestSheetDeleteCorpus deletes (each in its own run).
const deleteCorpusSheets = 8

// TestSheetDeleteCorpus deletes each of the first deleteCorpusSheets
// sheets of every corpus workbook, one plan each, through ParsePlan and
// Run with the real gate. A refusal must be a contract code; it is
// counted by code and detail. A save must pass checkDelete, leave the
// parts it does not list byte for byte, and leave no formula anywhere
// in the package naming the deleted sheet (staleRefs: cells, formats,
// validations, every extLst formula, names, tables, charts, drawings,
// form controls, hyperlinks) that did not already name it in a part
// that does not lex.
func TestSheetDeleteCorpus(t *testing.T) {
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
		for i, s := range wb.Sheets {
			if i == deleteCorpusSheets {
				break
			}
			gone := s.Name
			p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"sheet.delete","at":` + q(model.SheetID(gone)) + `}]}`))
			if len(errs) > 0 {
				(*r)["plan "+errs[0].Code]++
				continue
			}
			out := filepath.Join(t.TempDir(), "out.xlsx")
			got, err := Run(f.Path, p, Options{Out: out})
			if err != nil {
				var e *cli.Error
				if !errors.As(err, &e) || !corpusRefusals[e.Code] {
					t.Errorf("delete %q: %v", gone, err)
					(*r)["BUG"]++
					continue
				}
				(*r)["refused "+e.Code+": "+deleteReason(e, gone)]++
				continue
			}
			(*r)["ok"]++
			if got.Saved == "" {
				continue
			}
			written, err := os.ReadFile(out) //nolint:gosec // test output
			if err != nil {
				t.Fatal(err)
			}
			if zipReadable(data) {
				checkUntouched(t, data, written, got.Parts)
			}
			checkDelete(t, wb, data, written, gone)
			_, skippedIn, err := staleRefs(data, gone)
			if err != nil {
				continue // not a zip staleRefs reads
			}
			after, skipped, err := staleRefs(written, gone)
			if err != nil {
				t.Fatalf("output not scanned: %v", err)
			}
			for _, k := range slices.Sorted(maps.Keys(skipped)) {
				if !skippedIn[k] {
					t.Errorf("delete %q: output part %s does not lex", gone, k)
				}
			}
			for _, k := range slices.Sorted(maps.Keys(after)) {
				if hyperlinkKinds[k] {
					// A hyperlink location is a link, not a formula:
					// sheet.delete leaves it (counted, not failed).
					(*r)["left "+k]++
					continue
				}
				t.Errorf("delete %q: %d %s reference(s) still name it", gone, after[k], k)
				(*r)["stale "+k]++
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
		t.Logf("%-80s %d", k, total[k])
	}
}

// hyperlinkKinds are the staleRefs kinds of hyperlink locations (the
// hyperlink element's location and a relationship target "#location"),
// which sheet.delete does not rewrite.
var hyperlinkKinds = map[string]bool{
	"worksheets hyperlink@location": true, "_rels Relationship@Target": true,
}

// quotedOrNumber matches a double-quoted string or a run of digits.
var quotedOrNumber = regexp.MustCompile(`"[^"]*"|[0-9]+`)

// deleteReason is a refusal's detail (its message when it has none)
// with the deleted sheet's name as <sheet>, quoted strings as "…" and
// numbers as N, so that refusals of one kind count together.
func deleteReason(e *cli.Error, gone string) string {
	d := e.Detail
	if d == "" {
		d = e.Message
	}
	d = strings.ReplaceAll(d, gone, "<sheet>")
	d = quotedOrNumber.ReplaceAllStringFunc(d, func(m string) string {
		if m[0] == '"' {
			return `"…"`
		}
		return "N"
	})
	if len(d) > 90 {
		d = d[:90]
	}
	return d
}
