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
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/integrity"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// TestSheetDuplicateCorpus: on every corpus workbook, sheet.duplicate
// of its first sheet, through ParsePlan and Run with the real gate,
// either succeeds or is refused with a contract code a broken file or
// the op's own refusals explain (never internal or invalid_output). A
// copy keeps every other part byte for byte (checkDuplicateParts),
// reads as its source (sheetLook) and has the source's sheet-scoped
// names, and the source reads as before. It logs the outcomes, and
// the refusals by their detail with XLSX_CORPUS_REPORT set.
func TestSheetDuplicateCorpus(t *testing.T) {
	dir := xlsxCorpus()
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
		sh := wb.Sheets[0].Name
		name := "DD copy"
		for slices.ContainsFunc(wb.Sheets, func(s read.SheetEntry) bool { return strings.EqualFold(s.Name, name) }) {
			name += "+"
		}
		p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"sheet.duplicate","at":` + q(model.SheetID(sh)) + `,"name":` + q(name) + `}]}`))
		if len(errs) > 0 {
			(*r)["plan "+errs[0].Code]++
			return
		}
		out := filepath.Join(t.TempDir(), "out.xlsx")
		got, err := Run(f.Path, p, Options{Out: out})
		if err != nil {
			var e *cli.Error
			if errors.As(err, &e) && e.Code == cli.CodeInvalidOutput && copiedDefects(t, data, sh, e.Detail) {
				// A copy does not carry its source's defects: refused, as
				// the contract says (sheet.duplicate).
				(*r)["refused invalid_output (the source's own defects)"]++
				if os.Getenv("XLSX_CORPUS_REPORT") != "" {
					(*r)["refused invalid_output: "+classify(e)]++
				}
				return
			}
			if !errors.As(err, &e) || !corpusRefusals[e.Code] {
				t.Errorf("sheet.duplicate: %v", err)
				(*r)["BUG"]++
				return
			}
			(*r)["refused "+e.Code]++
			if os.Getenv("XLSX_CORPUS_REPORT") != "" {
				(*r)["refused "+e.Code+": "+classify(e)]++
			}
			return
		}
		(*r)["copied"]++
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if zipReadable(data) {
			checkDuplicateParts(t, data, written, got.Parts)
		}
		if a, b := sheetLook(t, written, name), sheetLook(t, data, sh); a != b {
			t.Errorf("the copy reads differently from %s:\n%.400s\n%.400s", sh, a, b)
		}
		if a, b := sheetLook(t, written, sh), sheetLook(t, data, sh); a != b {
			t.Errorf("the source %s reads differently after the copy", sh)
		}
		if a, b := scopedNames(t, written, name), scopedNames(t, data, sh); !mapsEqual(a, b) {
			t.Errorf("the copy's names %v, the source's %v", a, b)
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
	if total["copied"] == 0 {
		t.Error("no corpus sheet was copied")
	}
}

// gateKind is a finding in a gate refusal's detail: its kind and part.
var gateKind = regexp.MustCompile(`([a-z]+\.[a-z-]+) in (/[^ :(]+)`)

// copiedDefects reports whether every finding a gate refusal's detail
// names (kind in part) is of a kind the integrity check also finds in
// the source sheet sh of data: the copy carried its source's defect.
func copiedDefects(t *testing.T, data []byte, sh, detail string) bool {
	t.Helper()
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		return false
	}
	defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	w, err := edit.New(pkg)
	if err != nil {
		return false
	}
	ref, ok := w.SheetRef(sh)
	if !ok {
		return false
	}
	have := map[integrity.Kind]bool{}
	for _, f := range integrity.CheckScoped(data, integrity.Scope{Parts: []string{ref.Part}}).Kinds() {
		if opc.PartKey(f.Part) == opc.PartKey(ref.Part) {
			have[f.Kind] = true
		}
	}
	found := gateKind.FindAllStringSubmatch(detail, -1)
	for _, m := range found {
		if !have[integrity.Kind(m[1])] {
			return false
		}
	}
	return len(found) > 0
}
