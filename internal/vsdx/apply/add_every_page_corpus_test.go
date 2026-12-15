package apply

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
)

// addEveryPagePlans are the object.add plans of the every-page sweep,
// each with %s standing for the page address: a rectangle with text,
// and a straight connector.
var addEveryPagePlans = []struct{ name, plan string }{
	{"rect", `{"ops":[{"op":"object.add","at":"%s","geom":"rect","box":[72,72,72,36],"html":"<p>sweep</p>"}]}`},
	{"connector", `{"ops":[{"op":"object.add","at":"%s","kind":"connector","from":[72,72],"to":[216,144]}]}`},
}

// addEveryPageCounts are one drawing's tally of the every-page sweep.
type addEveryPageCounts struct {
	pages, applied, refused, internal, findings int
	loChecked, loFailed                         int
	refusedByCode                               map[string]int
}

// TestObjectAddEveryPageCorpus adds a shape and a connector (one plan
// each) to every page of every VSDX_CORPUS drawing: a plan either
// applies, with no integrity finding its input lacked and an output
// LibreOffice opens with the same page count, or is refused with one
// of the contract's codes other than internal. It is the corpus row of
// the empty-page fix (a page part with no Shapes element failed with
// internal). Visio is not available: that Visio opens the outputs is
// not checked. It skips without VSDX_CORPUS.
func TestObjectAddEveryPageCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" || os.Getenv("VSDX_CORPUS") == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *addEveryPageCounts) {
		r.refusedByCode = map[string]int{}
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		sum, err := read.Document(input, "BASE")
		if err != nil {
			return
		}
		var outputs []string
		wantPages := map[string]int{}
		for _, pe := range sum.Pages {
			r.pages++
			for _, p := range addEveryPagePlans {
				res, out, err := runPlan(t, f.Path, fmt.Sprintf(p.plan, pe.ID))
				if err != nil {
					code := errorCode(err)
					if code == cli.CodeInternal {
						r.internal++
						t.Errorf("%s %s %s: %v", f.Name, pe.ID, p.name, err)
						continue
					}
					r.refused++
					t.Logf("%s %s %s: refused: %v", f.Name, pe.ID, p.name, err)
					r.refusedByCode[code]++
					continue
				}
				r.applied++
				if added := addedFindings(t, f.Path, out); len(added) != 0 {
					r.findings++
					t.Errorf("%s %s %s: integrity findings the input lacked: %v", f.Name, pe.ID, p.name, added)
				}
				if res.Saved != "" {
					unique := filepath.Join(t.TempDir(), pe.ID+"-"+p.name+"-"+strconv.Itoa(len(outputs))+".vsdx")
					if err := os.Rename(out, unique); err != nil {
						t.Fatal(err)
					}
					outputs = append(outputs, unique)
					wantPages[unique] = len(sum.Pages)
				}
			}
		}
		checked, failures := libreOfficePages(t, outputs, wantPages)
		r.loChecked, r.loFailed = checked, len(failures)
		for _, msg := range failures {
			t.Errorf("%s: %s", f.Name, msg)
		}
	}, corpustest.MaxParallel(2))
	var pages, applied, refused, internal, findings, loChecked, loFailed int
	byCode := map[string]int{}
	for _, x := range res {
		pages += x.Value.pages
		applied += x.Value.applied
		refused += x.Value.refused
		internal += x.Value.internal
		findings += x.Value.findings
		loChecked += x.Value.loChecked
		loFailed += x.Value.loFailed
		for k, v := range x.Value.refusedByCode {
			byCode[k] += v
		}
	}
	t.Logf("vsdx object.add every page: %d files, %d pages, applied %d, refused %d %v, internal %d, new integrity findings %d, LibreOffice checked %d (failed %d)",
		len(res), pages, applied, refused, byCode, internal, findings, loChecked, loFailed)
}

// errorCode returns the contract code of an apply error: the first
// code of a cli.Errors, a *cli.Error's code, or internal for anything
// else.
func errorCode(err error) string {
	var errs cli.Errors
	if errors.As(err, &errs) && len(errs) > 0 {
		return errs[0].Code
	}
	var ce *cli.Error
	if errors.As(err, &ce) {
		return ce.Code
	}
	return cli.CodeInternal
}
