package apply

import (
	"errors"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
)

// layerOrderCounts are one corpus file's tally of the layer order
// pass: pages with two or more layers, and for the reverse and for
// deleting the first layer, the plans ok, refused (by reason), gated
// and failed.
type layerOrderCounts struct {
	pages                                int
	revOK, revRefused, delOK, delRefused int
	gated, bad                           int
	refusals                             map[string]int
}

// TestLayersOrderCorpus runs the layer order laws over every
// VSDX_CORPUS page with two or more layers: reversing the layers and
// deleting the first layer, each counted ok (checkLayerOrder: it
// reads back with every object on the same layers by name, less the
// deleted one; nothing untargeted changed; it is atomic), refused
// (operation_failed, by reason), gated (invalid_output whose finding
// the input already has) or failed, which fails the test. Visio is
// not available: that Visio reads the renumbered layers is not
// checked here (VE25). It skips without VSDX_CORPUS.
func TestLayersOrderCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *layerOrderCounts) {
		r.refusals = map[string]int{}
		pages, err := lawPages(f.Path)
		if err != nil {
			return
		}
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		inKinds := map[string]bool{}
		if findings, ferr := inputFindings(input); ferr == nil {
			for _, k := range findings {
				inKinds[k] = true
			}
		}
		for _, lp := range pages {
			n := len(lp.page.Layers)
			if n < 2 {
				continue
			}
			r.pages++
			for _, c := range []struct {
				what string
				keep []int
				ok   *int
				ref  *int
			}{
				{"reverse", reversed(n), &r.revOK, &r.revRefused},
				{"delete first", seq(1, n), &r.delOK, &r.delRefused},
			} {
				out := filepath.Join(t.TempDir(), "try"+filepath.Ext(f.Path))
				_, err := Run(f.Path, &ops.Plan{Ops: []ops.Spec{layerOrderPlan(lp.page, c.keep)}}, Options{Out: out})
				var ce *cli.Error
				switch {
				case err == nil:
				case errors.As(err, &ce) && ce.Code == cli.CodeOperationFailed:
					*c.ref++
					r.refusals[c.what+": "+refusalKind(ce.Message)]++
					continue
				case errors.As(err, &ce) && ce.Code == cli.CodeInvalidOutput && inKinds[firstWord(ce.Detail)]:
					r.gated++
					r.refusals[c.what+": gate: "+firstWord(ce.Detail)]++
					continue
				default:
					r.bad++
					t.Errorf("%s %s %s: %v", f.Name, lp.page.ID, c.what, err)
					continue
				}
				failed := t.Failed()
				if err := checkLayerOrder(t, f.Path, lp, c.keep); err != nil {
					t.Errorf("%s %s %s: refused on the second run: %v", f.Name, lp.page.ID, c.what, err)
				}
				if t.Failed() && !failed {
					r.bad++
					continue
				}
				*c.ok++
			}
		}
	}, corpustest.MaxParallel(2))
	var total layerOrderCounts
	total.refusals = map[string]int{}
	for _, r := range res {
		if !r.Ran {
			continue
		}
		v := r.Value
		total.pages += v.pages
		total.revOK += v.revOK
		total.revRefused += v.revRefused
		total.delOK += v.delOK
		total.delRefused += v.delRefused
		total.gated += v.gated
		total.bad += v.bad
		for k, n := range v.refusals {
			total.refusals[k] += n
		}
	}
	t.Logf("vsdx layer order corpus: %d files, %d pages with 2+ layers; reverse ok %d, refused %d; delete first ok %d, refused %d; gated %d, failed %d; refusals %v",
		len(res), total.pages, total.revOK, total.revRefused, total.delOK, total.delRefused, total.gated, total.bad, total.refusals)
	if !corpustest.Sharded() && total.revOK == 0 {
		t.Error("no corpus layer reverse succeeded")
	}
}

// seq returns the places from to n-1.
func seq(from, n int) []int {
	out := make([]int, 0, n-from)
	for i := from; i < n; i++ {
		out = append(out, i)
	}
	return out
}
