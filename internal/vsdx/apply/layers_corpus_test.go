package apply

import (
	"errors"
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// layerCorpusCounts are one corpus file's layers tally: pages and
// objects written back (with layers and members among them), and the
// new layer with the first object on it: ok, refused, gated, failed.
type layerCorpusCounts struct {
	pages, layers, objects, members int
	tried, ok, refused, gated, bad  int
	refusals                        map[string]int
}

// layerCorpusName is the layer the corpus pass adds.
const layerCorpusName = "Corpus layer"

// TestLayersCorpus runs layers over every VSDX_CORPUS drawing: on
// every readable page, one plan writes back the layers read shows for
// the page (page.set) and every object (object.set), which must write
// nothing (no output file); then page 1 gets a new layer and its first
// top-level object is put on it, in one plan, counted ok (the output
// passes the integrity gate, read shows the layer with the next index
// and the object on it, and every other object's layers are as
// before), refused (operation_failed, named), gated (invalid_output
// whose finding the input already has) or failed, which fails the
// test. Visio is not available: that Visio opens the outputs is not
// checked here (VE25). It skips without VSDX_CORPUS.
func TestLayersCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *layerCorpusCounts) {
		r.refusals = map[string]int{}
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		sum, err := read.Document(input, "BASE")
		if err != nil || len(sum.Pages) == 0 {
			return
		}
		for _, pe := range sum.Pages {
			page, err := read.PageModel(input, pe.ID, read.Options{})
			if err != nil {
				continue
			}
			layers := lawLayers(page)
			specs := []ops.Spec{&ops.PageSetSpec{At: page.ID, Layers: &layers}}
			r.pages++
			r.layers += len(layers)
			for _, o := range page.Objects {
				members := slices.Clone(o.Layers)
				if members == nil {
					members = []string{}
				}
				if len(members) > 0 {
					r.members++
				}
				specs = append(specs, &ops.ObjectSetSpec{At: o.ID, Layers: &members})
				r.objects++
			}
			out := filepath.Join(t.TempDir(), "same"+filepath.Ext(f.Path))
			if _, err := Run(f.Path, &ops.Plan{Ops: specs}, Options{Out: out}); err != nil {
				t.Errorf("%s %s: writing read's layers back: %v", f.Name, pe.ID, err)
				continue
			}
			if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
				t.Errorf("%s %s: writing read's layers back wrote the output", f.Name, pe.ID)
			}
		}
		page, err := read.PageModel(input, sum.Pages[0].ID, read.Options{})
		if err != nil {
			return
		}
		var first *model.Object
		for _, o := range page.Objects {
			if o.Parent == "" {
				first = o
				break
			}
		}
		if first == nil {
			return
		}
		r.tried++
		layers := lawLayers(page)
		name := layerCorpusName
		layers = append(layers, ops.LayerSpec{Name: &name})
		layerID := vsd.LayerID(page.ID, layerCorpusName)
		members := append(slices.Clone(first.Layers), layerID)
		out := filepath.Join(t.TempDir(), "out"+filepath.Ext(f.Path))
		_, err = Run(f.Path, &ops.Plan{Ops: []ops.Spec{
			&ops.PageSetSpec{At: page.ID, Layers: &layers},
			&ops.ObjectSetSpec{At: first.ID, Layers: &members},
		}}, Options{Out: out})
		inKinds := map[string]bool{}
		if findings, ferr := inputFindings(input); ferr == nil {
			for _, k := range findings {
				inKinds[k] = true
			}
		}
		var ce *cli.Error
		switch {
		case err == nil:
		case errors.As(err, &ce) && ce.Code == cli.CodeOperationFailed:
			r.refused++
			r.refusals[refusalKind(ce.Message)]++
			return
		case errors.As(err, &ce) && ce.Code == cli.CodeInvalidOutput && inKinds[firstWord(ce.Detail)]:
			r.gated++
			r.refusals["gate: "+firstWord(ce.Detail)]++
			return
		default:
			r.bad++
			t.Errorf("%s: a new layer on %s: %v", f.Name, first.ID, err)
			return
		}
		data, err := os.ReadFile(out)
		if err != nil {
			r.bad++
			t.Errorf("%s: %v", f.Name, err)
			return
		}
		after, err := read.PageModel(data, sum.Pages[0].ID, read.Options{})
		if err != nil {
			r.bad++
			t.Errorf("%s: reading the output: %v", f.Name, err)
			return
		}
		if !layerCorpusCheck(t, f.Name, page, after, first.ID, layerID) {
			r.bad++
			return
		}
		r.ok++
	}, corpustest.MaxParallel(2))
	var total layerCorpusCounts
	total.refusals = map[string]int{}
	for _, r := range res {
		if !r.Ran {
			continue
		}
		v := r.Value
		total.pages += v.pages
		total.layers += v.layers
		total.objects += v.objects
		total.members += v.members
		total.tried += v.tried
		total.ok += v.ok
		total.refused += v.refused
		total.gated += v.gated
		total.bad += v.bad
		for k, n := range v.refusals {
			total.refusals[k] += n
		}
	}
	t.Logf("vsdx layers corpus: %d files; identity %d pages (%d layers), %d objects (%d on a layer); new layer on %d: ok %d, refused %d, gated %d, failed %d; refusals %v",
		len(res), total.pages, total.layers, total.objects, total.members, total.tried, total.ok, total.refused, total.gated, total.bad, total.refusals)
	if !corpustest.Sharded() && total.ok == 0 {
		t.Error("no corpus layer write succeeded")
	}
}

// layerCorpusCheck reports whether after, the page written with a new
// layer layerID and the object first put on it, reads as wanted from
// before: the layers of before followed by the new one, visible and
// printed, with an index after theirs (after any index an object names
// with no layer row, too, which the object list check proves); first on its old layers and the new one;
// every other object on its old layers. It reports each difference.
func layerCorpusCheck(t *testing.T, name string, before, after *model.Page, first, layerID string) bool {
	t.Helper()
	if len(after.Layers) != len(before.Layers)+1 {
		t.Errorf("%s: %d layers after adding one to %d", name, len(after.Layers), len(before.Layers))
		return false
	}
	next := 0
	for _, l := range before.Layers {
		next = max(next, l.Index+1)
	}
	added := after.Layers[len(after.Layers)-1]
	if added.ID != layerID || added.Index < next || !added.Visible || !added.Print || added.Lock {
		t.Errorf("%s: new layer reads %+v, want %s index %d or more, visible, print", name, added, layerID, next)
		return false
	}
	was := map[string][]string{}
	for _, o := range before.Objects {
		was[o.ID] = o.Layers
	}
	ok := true
	for _, o := range after.Objects {
		want := was[o.ID]
		if o.ID == first {
			want = append(slices.Clone(want), layerID)
		}
		if !slices.Equal(o.Layers, want) {
			t.Errorf("%s: %s layers %v, want %v", name, o.ID, o.Layers, want)
			ok = false
		}
	}
	return ok
}
