package ops_test

import (
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
)

// shownCounts are one drawing's tally of TestSetTransformShownCorpus:
// object.set plans tried, refused (by code, path and message with its
// addresses blanked) and those that wrote a part, with what they wrote.
type shownCounts struct {
	tried, refused int
	reasons        map[string]int
	wrote          map[string]string
}

// shownAddress matches the page and shape addresses of a refusal
// message, blanked so refusals tally by kind.
var shownAddress = regexp.MustCompile(`(page|master)\d+(/s\d+(~\d+)?)?`)

// TestSetTransformShownCorpus is the D12 property over the corpus: for
// every object with a box on every readable page of every VSDX_CORPUS
// drawing, object.set of the box, rot, flip_h and flip_v read shows
// for it, in points and in inches, writes nothing (parts and changed
// empty). A plan may be refused (an object.set the shape does not
// take, such as a container member, refuses before comparing); it is
// counted by kind and logged, never a write. It skips only when
// VSDX_CORPUS is unset. Visio is not available: nothing here opens
// a file in it, and nothing is written for it to open.
func TestSetTransformShownCorpus(t *testing.T) {
	if os.Getenv("VSDX_CORPUS") == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	dir := corpusDir(t)
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *shownCounts) {
		r.reasons, r.wrote = map[string]int{}, map[string]string{}
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		sum, err := read.Document(input, "BASE")
		if err != nil {
			return
		}
		for _, pe := range sum.Pages {
			for _, units := range []string{"pt", "in"} {
				raw, err := read.Page(input, "BASE", pe.ID, read.Options{Units: units})
				if err != nil {
					continue
				}
				for _, spec := range shownSpecs(t, raw) {
					r.tried++
					key := fmt.Sprintf("%s %s %s", f.Name, spec.At, units)
					out := filepath.Join(t.TempDir(), "out"+filepath.Ext(f.Path))
					p := &ops.Plan{Units: units, Ops: []ops.Spec{spec}}
					result, err := apply.Run(f.Path, p, apply.Options{Out: out})
					var ce *cli.Error
					switch {
					case errors.As(err, &ce):
						r.refused++
						r.reasons[ce.Code+" "+ce.Path+": "+shownAddress.ReplaceAllString(ce.Message, "<addr>")]++
					case err != nil:
						t.Errorf("%s: %v", key, err)
					case len(result.Parts) != 0 || len(result.Changed) != 0:
						r.wrote[key] = fmt.Sprintf("parts %v changed %v", result.Parts, result.Changed)
					}
				}
			}
		}
	})
	tried, refused := 0, 0
	reasons := map[string]int{}
	wrote := map[string]string{}
	for _, x := range res {
		tried += x.Value.tried
		refused += x.Value.refused
		for k, v := range x.Value.reasons {
			reasons[k] += v
		}
		maps.Copy(wrote, x.Value.wrote)
	}
	t.Logf("shown corpus: %d files, %d plans tried, %d refused, %d wrote", len(res), tried, refused, len(wrote))
	for _, k := range slices.Sorted(maps.Keys(reasons)) {
		t.Logf("refused %5d %s", reasons[k], k)
	}
	for _, k := range slices.Sorted(maps.Keys(wrote)) {
		t.Errorf("wrote: %s: %s", k, wrote[k])
	}
	if !corpustest.Sharded() && tried == 0 {
		t.Error("the corpus has no object with a box")
	}
}

// shownSpecs returns, for each object of one read page (read.Page's
// JSON) that shows a box, the object.set of that box with its rot
// (0 when read shows none) and flips.
func shownSpecs(t *testing.T, page []byte) []*ops.ObjectSetSpec {
	t.Helper()
	var pg struct {
		Objects []struct {
			ID    string        `json:"id"`
			Box   []json.Number `json:"box"`
			Rot   json.Number   `json:"rot"`
			FlipH bool          `json:"flip_h"`
			FlipV bool          `json:"flip_v"`
		} `json:"objects"`
	}
	if err := json.Unmarshal(page, &pg); err != nil {
		t.Fatalf("page json: %v", err)
	}
	var out []*ops.ObjectSetSpec
	for _, o := range pg.Objects {
		if len(o.Box) != 4 {
			continue
		}
		box := make([]float64, 4)
		for i, n := range o.Box {
			v, err := n.Float64()
			if err != nil {
				t.Fatalf("%s box %v: %v", o.ID, o.Box, err)
			}
			box[i] = v
		}
		rot := 0.0
		if o.Rot != "" {
			v, err := o.Rot.Float64()
			if err != nil {
				t.Fatalf("%s rot %q: %v", o.ID, o.Rot, err)
			}
			rot = v
		}
		fh, fv := o.FlipH, o.FlipV
		out = append(out, &ops.ObjectSetSpec{At: o.ID, Box: box, Rot: &rot, FlipH: &fh, FlipV: &fv})
	}
	return out
}
