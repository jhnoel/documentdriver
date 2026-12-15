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
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// renameSweepFiles is how many corpus workbooks TestRenameSweepCorpus
// takes, spread evenly over the sorted corpus.
const renameSweepFiles = 100

// renameSweepName is the name TestRenameSweepCorpus renames to: it needs
// quotes in a reference and holds an apostrophe, which a quoted
// reference doubles.
const renameSweepName = "DD o'q x"

// TestRenameSweepCorpus renames every sheet of renameSweepFiles corpus
// workbooks (sheet.rename through ParsePlan and Run with the real gate)
// to renameSweepName and checks two things. One way, no formula, table,
// conditional format, validation, extension, defined name, hyperlink
// (cell or drawing), chart or pivot reference in the output still names
// the old sheet (staleRefs), and only the listed parts changed. There
// and back in one plan, the plan writes nothing unless the input spells
// a reference in a form the rename does not keep (another case of the
// name, quotes the name does not need): those are counted by part, and
// a part written for any other reason fails. A refusal must be a
// contract code; refusals are counted by code and detail.
func TestRenameSweepCorpus(t *testing.T) {
	dir := xlsxCorpus(t)
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	all := xlsxFiles(dir)
	var paths []string
	for i := 0; i < renameSweepFiles && i < len(all); i++ {
		paths = append(paths, all[i*len(all)/min(renameSweepFiles, len(all))])
	}
	res := corpustest.Run(t, corpustest.Files(paths, dir), func(t *testing.T, f corpustest.File, r *map[string]int) {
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
		for _, s := range wb.Sheets {
			renameSweepSheet(t, f.Path, data, s.Name, *r)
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

// renameSweepSheet is TestRenameSweepCorpus on sheet old of the workbook
// at path (data its bytes), counting outcomes in r.
func renameSweepSheet(t *testing.T, path string, data []byte, old string, r map[string]int) {
	t.Helper()
	r["sheets"]++
	if strings.EqualFold(old, renameSweepName) {
		r["skipped: already the sweep name"]++
		return
	}
	run := func(plan string) (*Result, string, error) {
		p, errs := ops.ParsePlan([]byte(plan))
		if len(errs) > 0 {
			return nil, "", errors.New(errs[0].Code + " " + errs[0].Message)
		}
		out := filepath.Join(t.TempDir(), "out.xlsx")
		got, err := Run(path, p, Options{Out: out})
		return got, out, err
	}
	refused := func(what string, err error) {
		var e *cli.Error
		if !errors.As(err, &e) || !corpusRefusals[e.Code] {
			t.Errorf("%s %q: %v", what, old, err)
			r["BUG"]++
			return
		}
		r["refused "+what+" "+e.Code+": "+classify(e)]++
	}
	op := func(from, to string) string {
		return `{"op":"sheet.rename","at":` + q(model.SheetID(from)) + `,"name":` + q(to) + `}`
	}

	got, out, err := run(`{"ops":[` + op(old, renameSweepName) + `]}`)
	if err != nil {
		refused("rename", err)
		return
	}
	r["renamed"]++
	if got.Saved != "" {
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if zipReadable(data) {
			checkUntouched(t, data, written, got.Parts)
		}
		before, skippedIn, err := staleRefs(data, old)
		if err != nil {
			r["input not a readable zip"]++
		} else {
			after, skipped, err := staleRefs(written, old)
			if err != nil {
				t.Fatalf("output not scanned: %v", err)
			}
			for _, k := range slices.Sorted(maps.Keys(skipped)) {
				if !skippedIn[k] {
					t.Errorf("rename %q: output part %s does not lex", old, k)
				}
			}
			for _, k := range slices.Sorted(maps.Keys(after)) {
				t.Errorf("rename %q: %d %s reference(s) still name the old sheet", old, after[k], k)
			}
			for _, k := range slices.Sorted(maps.Keys(before)) {
				r["rewritten "+k]++
			}
		}
	}

	back, out, err := run(`{"ops":[` + op(old, renameSweepName) + `,` + op(renameSweepName, old) + `]}`)
	if err != nil {
		refused("there and back", err)
		return
	}
	if back.Saved == "" && len(back.Parts) == 0 {
		r["there and back: parts []"]++
		return
	}
	written, err := os.ReadFile(out) //nolint:gosec // test output
	if err != nil {
		t.Fatal(err)
	}
	bp, err := xlsxtest.Parts(data)
	if err != nil {
		t.Fatal(err)
	}
	ap, err := xlsxtest.Parts(written)
	if err != nil {
		t.Fatal(err)
	}
	for _, part := range back.Parts {
		name := strings.TrimPrefix(part, "/")
		if why := respelt(string(bp[name]), string(ap[name]), old); why != "" {
			r["there and back wrote "+filepath.Base(filepath.Dir(name))+": "+why]++
			continue
		}
		t.Errorf("there and back of %q wrote %s, which differs from the input other than in how a reference to the sheet is spelt", old, part)
		r["BUG there and back"]++
	}
}

// respelt says why part text after differs from before, when the only
// differences are references to sheet old spelt another way in before
// and what follows from rewriting them, and "" otherwise: "quotes" (the
// input quotes a name that needs none), "case" (the name in another
// case), "entity" (the input escapes the quotes as &apos;, and the
// restored text writes them as they are), each with "+fullCalcOnLoad"
// when the workbook part also gained the recalculation flag a changed
// defined name sets. It compares the two with every spelling of the
// reference replaced by the one the rename writes.
func respelt(before, after, old string) string {
	if before == after {
		return ""
	}
	why, calc := "", ""
	if strings.Contains(after, ` fullCalcOnLoad="1"`) && !strings.Contains(before, `fullCalcOnLoad=`) {
		after, calc = strings.Replace(after, ` fullCalcOnLoad="1"`, "", 1), "+fullCalcOnLoad"
	}
	for _, step := range []struct {
		name string
		fn   func(string) string
	}{
		{"entity", func(s string) string { return strings.ReplaceAll(s, "&apos;", "'") }},
		{"quotes", func(s string) string {
			if formula.NeedsQuote(old) {
				return s
			}
			return strings.ReplaceAll(s, "'"+old+"'!", old+"!")
		}},
		{"case", strings.ToLower},
	} {
		before, after = step.fn(before), step.fn(after)
		if why == "" || before != after {
			why = step.name
		}
		if before == after {
			return why + calc
		}
	}
	return ""
}
