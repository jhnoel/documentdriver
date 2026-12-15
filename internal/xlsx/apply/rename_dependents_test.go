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
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// renameDependents returns the bytes sheet.rename rewrites outside the
// cells, by part name: every table part (xl/tables/) whole, and each
// worksheet's own extLst element (the worksheet root's child, not a
// cfRule's) as its bytes. ok is false when a worksheet does not lex.
func renameDependents(pkg []byte) (map[string]string, bool, error) {
	parts, err := xlsxtest.Parts(pkg)
	if err != nil {
		return nil, false, err
	}
	out := map[string]string{}
	for name, body := range parts {
		switch {
		case strings.HasPrefix(name, "xl/tables/") && strings.HasSuffix(name, ".xml"):
			out[name] = string(body)
		case strings.HasPrefix(name, "xl/worksheets/") && strings.HasSuffix(name, ".xml") && !strings.Contains(name, "/_rels/"):
			ext, ok := rootExtLst(string(body))
			if !ok {
				return nil, false, nil
			}
			if ext != "" {
				out[name] = ext
			}
		}
	}
	return out, true, nil
}

// rootExtLst is the bytes of src's extLst element at depth one (a child
// of the root element), "" when there is none; false when xmlscan cannot
// lex src.
func rootExtLst(src string) (string, bool) {
	depth, start := 0, -1
	for i := 0; i < len(src); {
		tok, err := xmlscan.Next(src, i)
		if err != nil {
			return "", false
		}
		i = tok.End
		switch tok.Kind {
		case xmlscan.StartTag:
			depth++
			if depth == 2 && tok.Local(src) == "extLst" {
				start = tok.Start
			}
		case xmlscan.EmptyTag:
			if depth == 1 && tok.Local(src) == "extLst" {
				return src[tok.Start:tok.End], true
			}
		case xmlscan.EndTag:
			if depth == 2 && start >= 0 {
				return src[start:tok.End], true
			}
			depth--
		}
	}
	return "", true
}

// renameRun renames sheet from to name in the workbook at in, saving to
// out through ParsePlan and Run with the real gate.
func renameRun(in, out, from, name string) (*Result, error) {
	p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"sheet.rename","at":` + q(model.SheetID(from)) + `,"name":` + q(name) + `}]}`))
	if len(errs) > 0 {
		return nil, errs
	}
	return Run(in, p, Options{Out: out})
}

// TestRenameBackIdentity is the identity law for the parts sheet.rename
// rewrites beyond the cells: renaming a sheet that another sheet's
// table column formulas and x14 extension formulas read, then renaming
// it back, leaves those table parts and that sheet's extLst byte for
// byte as they were (the forms are stored as Excel writes them, the
// quoted name in canonical case).
func TestRenameBackIdentity(t *testing.T) {
	b := renameEndToEndBook()
	in, err := b.Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	dir := t.TempDir()
	mid, back := filepath.Join(dir, "mid.xlsx"), filepath.Join(dir, "back.xlsx")
	if _, err := renameRun(in, mid, "Old Name", "New"); err != nil {
		t.Fatal(err)
	}
	if _, err := renameRun(mid, back, "New", "Old Name"); err != nil {
		t.Fatal(err)
	}
	want, _ := readDependents(t, in)
	if len(want) != 2 {
		t.Fatalf("fixture dependents: %v", slices.Sorted(maps.Keys(want)))
	}
	midDeps, _ := readDependents(t, mid)
	for name, text := range midDeps {
		if text == want[name] {
			t.Errorf("%s not rewritten by the first rename", name)
		}
	}
	got, _ := readDependents(t, back)
	for _, name := range slices.Sorted(maps.Keys(want)) {
		if got[name] != want[name] {
			t.Errorf("%s after rename and back:\n%s\nwant\n%s", name, got[name], want[name])
		}
	}
}

// readDependents is renameDependents of the file at path, failing t on
// an error or a worksheet that does not lex.
func readDependents(t *testing.T, path string) (map[string]string, []byte) {
	t.Helper()
	data, err := os.ReadFile(path) //nolint:gosec // test file
	if err != nil {
		t.Fatal(err)
	}
	deps, ok, err := renameDependents(data)
	if err != nil || !ok {
		t.Fatalf("dependents of %s: %v (lexes %v)", path, err, ok)
	}
	return deps, data
}

// TestRenameDependentsCorpus renames every sheet of every corpus
// workbook that has a table part or a worksheet extension list (through
// ParsePlan and Run with the real gate), and checks that no formula in
// the saved output still names the old sheet (staleRefs: cells, names,
// CF and DV, table columns, every extLst formula, and the constructs
// the rename refuses), then renames it back and checks that the table
// parts and worksheet extLsts are byte for byte the input's. A refusal
// must be a contract code. The intended difference from identity: a
// reference stored in another case than the sheet's ('old name'!A1) or
// in a CDATA section comes back in the sheet's case as escaped text;
// those are counted, not failed, when folding case and CDATA makes the
// two equal. It logs the counts by outcome.
func TestRenameDependentsCorpus(t *testing.T) {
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
		deps, ok, err := renameDependents(data)
		if err != nil || !ok || len(deps) == 0 {
			return
		}
		wb, err := read.Workbook(data, read.Options{})
		if err != nil || len(wb.Sheets) == 0 {
			(*r)["no summary"]++
			return
		}
		(*r)["workbooks"]++
		for _, s := range wb.Sheets {
			old := s.Name
			const name = "DD renamed"
			dir := t.TempDir()
			mid, back := filepath.Join(dir, "mid.xlsx"), filepath.Join(dir, "back.xlsx")
			if _, err := renameRun(f.Path, mid, old, name); err != nil {
				var e *cli.Error
				if !errors.As(err, &e) || !corpusRefusals[e.Code] {
					t.Errorf("rename %q: %v", old, err)
					continue
				}
				(*r)["refused "+e.Code+": "+classify(e)]++
				continue
			}
			(*r)["renamed"]++
			written, err := os.ReadFile(mid) //nolint:gosec // test output
			if err != nil {
				t.Fatal(err)
			}
			before, _, err := staleRefs(data, old)
			if err != nil {
				(*r)["input not a readable zip"]++
				continue
			}
			for _, k := range slices.Sorted(maps.Keys(before)) {
				if strings.HasPrefix(k, "tables ") || strings.HasPrefix(k, "worksheets ext ") {
					(*r)["rewritten "+k]++
				}
			}
			after, _, err := staleRefs(written, old)
			if err != nil {
				t.Fatalf("output not scanned: %v", err)
			}
			for _, k := range slices.Sorted(maps.Keys(after)) {
				t.Errorf("rename %q: %d %s reference(s) still name it", old, after[k], k)
			}
			if _, err := renameRun(mid, back, name, old); err != nil {
				var e *cli.Error
				if errors.As(err, &e) && e.Code == cli.CodeInvalidOperation && e.Path == "ops[0].name" {
					(*r)["back refused: the old name breaks the name rule"]++
					continue
				}
				t.Errorf("rename %q back: %v", old, err)
				continue
			}
			got, _ := readDependents(t, back)
			for _, part := range slices.Sorted(maps.Keys(deps)) {
				switch {
				case got[part] == deps[part]:
					(*r)["back: identical part"]++
				case foldRefs(got[part], old) == foldRefs(deps[part], old):
					(*r)["back: identical but for case or CDATA"]++
				default:
					t.Errorf("rename %q and back changed %s:\n%s\nwant\n%s", old, part, got[part], deps[part])
				}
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
	if total["renamed"] == 0 {
		t.Error("no corpus workbook with a table or an extension list was renamed")
	}
	for _, k := range slices.Sorted(maps.Keys(total)) {
		t.Logf("%-70s %d", k, total[k])
	}
}

// foldRefs is src with CDATA sections replaced by their escaped text and
// every spelling of sheet name old in another case made old, for TestRenameDependentsCorpus'
// intended differences.
func foldRefs(src, old string) string {
	var b strings.Builder
	for i := 0; i < len(src); {
		tok, err := xmlscan.Next(src, i)
		if err != nil {
			return src
		}
		text := src[tok.Start:tok.End]
		if tok.Kind == xmlscan.CData {
			text = xmlscan.EscapeText(text[9 : len(text)-3])
		}
		b.WriteString(text)
		i = tok.End
	}
	return regexp.MustCompile("(?i)"+regexp.QuoteMeta(old)).ReplaceAllLiteralString(b.String(), old)
}
