package apply

import (
	"bytes"
	"errors"
	"io/fs"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// The layer order laws are checked outside laws.Suite because a
// renumbering writes two parts, the page's Layer rows in pages.xml
// and the memberships in the page's contents part, and the harness's
// untargeted law allows one changed part per plan. Each law of the
// harness is checked here in the same terms: identity (the
// page-layers suite's, unchanged), read after write by name,
// untargeted bytes part by part (layerOrderUntargeted), atomicity
// (a failing operation after the write, and save-stage faults) and
// sequencing (an order and its inverse in one plan give the input's
// bytes back).

// layerOrderPlan returns page.set layers keeping the layers of p at
// the places keep lists, in that order: keep is a list of places in
// p.Layers.
func layerOrderPlan(p *model.Page, keep []int) *ops.PageSetSpec {
	all := lawLayers(p)
	out := make([]ops.LayerSpec, len(keep))
	for i, k := range keep {
		out[i] = all[k]
	}
	return &ops.PageSetSpec{At: p.ID, Layers: &out}
}

// layerOrderWant returns what read shows after keep is written on p:
// the kept layers' names in keep's order, and each object's layer
// addresses with the deleted layers left out, in their order.
func layerOrderWant(p *model.Page, keep []int) (names []string, members map[string][]string) {
	kept := map[string]bool{}
	for _, k := range keep {
		names = append(names, p.Layers[k].Name)
		kept[p.Layers[k].ID] = true
	}
	members = map[string][]string{}
	for _, o := range p.Objects {
		var m []string
		for _, id := range o.Layers {
			if kept[id] {
				m = append(m, id)
			}
		}
		members[o.ID] = m
	}
	return names, members
}

// layerOrderOwned returns the stored IDs of the objects of p whose
// memberships keep renumbers or drops: those on a layer whose index
// changes or that is deleted. A renumbering may rewrite only them.
func layerOrderOwned(p *model.Page, keep []int) map[string]bool {
	moved := map[string]bool{}
	kept := map[int]bool{}
	for i, k := range keep {
		kept[k] = true
		if p.Layers[k].Index != i {
			moved[p.Layers[k].ID] = true
		}
	}
	for k, l := range p.Layers {
		if !kept[k] {
			moved[l.ID] = true
		}
	}
	owned := map[string]bool{}
	for _, o := range p.Objects {
		if slices.ContainsFunc(o.Layers, func(id string) bool { return moved[id] }) {
			if a, err := vsd.Parse(o.ID); err == nil {
				owned[strconv.FormatUint(uint64(a.Shape), 10)] = true
			}
		}
	}
	return owned
}

// layerOrderReadBack checks that page pageID of the drawing at path
// reads as names and members, reporting each difference, and reports
// whether it does.
func layerOrderReadBack(t *testing.T, path, pageID string, names []string, members map[string][]string) bool {
	t.Helper()
	pages, err := lawPages(path)
	if err != nil {
		t.Errorf("%s: reading the output: %v", pageID, err)
		return false
	}
	for _, lp := range pages {
		if lp.page.ID != pageID {
			continue
		}
		var got []string
		for i, l := range lp.page.Layers {
			got = append(got, l.Name)
			if l.Index != i {
				t.Errorf("%s: layer %s has index %d at place %d", pageID, l.Name, l.Index, i)
				return false
			}
		}
		if !slices.Equal(got, names) {
			t.Errorf("%s: layers %v, want %v", pageID, got, names)
			return false
		}
		ok := true
		for _, o := range lp.page.Objects {
			if !slices.Equal(o.Layers, members[o.ID]) {
				t.Errorf("%s: %s layers %v, want %v", pageID, o.ID, o.Layers, members[o.ID])
				ok = false
			}
		}
		return ok
	}
	t.Errorf("no page %s in the output", pageID)
	return false
}

// layerOrderUntargeted checks the untargeted law for a renumbering of
// a page whose contents are part pagePart: the output dst differs
// from src only in pages.xml (pagesPart, which has no units) and in
// pagePart, and in pagePart only in the Shape units owned lists (by
// stored ID). It compares src with a package that takes only
// pages.xml from dst, then that package with dst, with laws.Untargeted.
func layerOrderUntargeted(t *testing.T, src, dst, pagesPart, pagePart string, owned map[string]bool) {
	t.Helper()
	a, err := laws.Parts(src)
	if err != nil {
		t.Fatal(err)
	}
	b, err := laws.Parts(dst)
	if err != nil {
		t.Fatal(err)
	}
	a[pagesPart] = b[pagesPart]
	members := []opc.ZipMember{{Name: "[Content_Types].xml", Body: string(a["/[Content_Types].xml"])}}
	for _, name := range slices.Sorted(maps.Keys(a)) {
		if name != "/[Content_Types].xml" {
			members = append(members, opc.ZipMember{Name: strings.TrimPrefix(name, "/"), Body: string(a[name])})
		}
	}
	data, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	mid := filepath.Join(t.TempDir(), "mid"+filepath.Ext(src))
	if err := os.WriteFile(mid, data, 0o600); err != nil {
		t.Fatal(err)
	}
	if err := laws.Untargeted(src, mid, pagesPart, edit.Units(), func(*tree.Node) bool { return true }); err != nil {
		t.Errorf("untargeted outside pages.xml: %v", err)
	}
	owns := func(e *tree.Node) bool {
		if e.Local() != vsd.ElemShape {
			return false
		}
		id, _ := e.Attr("ID")
		return owned[id]
	}
	if err := laws.Untargeted(mid, dst, pagePart, edit.Units(), owns); err != nil {
		t.Errorf("untargeted in %s: %v", pagePart, err)
	}
}

// layerOrderAtomic checks atomicity for plan: with a failing
// operation after it, and with a fault at the first write of the
// save, the plan fails and leaves the file as it was.
func layerOrderAtomic(t *testing.T, src string, plan ops.Spec) {
	t.Helper()
	path := laws.Private(t, src)
	before, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := Run(path, &ops.Plan{Ops: []ops.Spec{plan, lawFail().(ops.Spec)}}, Options{}); err == nil {
		t.Error("a renumbering followed by a failing op succeeded")
	}
	restore := opc.SetFaultHookFor(path, func(stage, _ string) error {
		if stage == opc.StageWrite {
			return errors.New("injected at write")
		}
		return nil
	})
	_, err = Run(path, &ops.Plan{Ops: []ops.Spec{plan}}, Options{})
	restore()
	if err == nil {
		t.Error("a renumbering saved with a fault at write")
	}
	if after, rerr := os.ReadFile(path); rerr != nil || !bytes.Equal(before, after) {
		t.Errorf("a failed renumbering changed the file (%v)", rerr)
	}
}

// checkLayerOrder writes keep (places in lp's layers, in their new
// order; a place left out is deleted) on lp's page of the drawing at
// src and checks the laws: it reads back by name, nothing untargeted
// changed, and it is atomic. It returns the error of a refused plan
// (operation_failed), which it does not check further, and fails the
// test on any other error.
func checkLayerOrder(t *testing.T, src string, lp lawPage, keep []int) error {
	t.Helper()
	plan := layerOrderPlan(lp.page, keep)
	dst := filepath.Join(t.TempDir(), "order"+filepath.Ext(src))
	if _, err := Run(src, &ops.Plan{Ops: []ops.Spec{plan}}, Options{Out: dst}); err != nil {
		if lawRefused(err) {
			return err
		}
		t.Errorf("%s: layers %v: %v", lp.page.ID, keep, err)
		return nil
	}
	names, members := layerOrderWant(lp.page, keep)
	layerOrderReadBack(t, dst, lp.page.ID, names, members)
	layerOrderUntargeted(t, src, dst, lp.pagesPart, lp.part, layerOrderOwned(lp.page, keep))
	layerOrderAtomic(t, src, plan)
	return nil
}

// reversed returns the places 0 to n-1 in reverse order.
func reversed(n int) []int {
	out := make([]int, n)
	for i := range out {
		out[i] = n - 1 - i
	}
	return out
}

// TestLawsLayerOrder checks the layer order laws on every page with
// two or more layers of V1 to V17 (V8's page0) and of V8 with s1's
// membership local on a three-layer page: reversing the layers, and
// deleting the first layer, read back with every object on the same
// layers by name (less the deleted one), nothing untargeted changes,
// the write is atomic, and reversing twice in one plan gives the
// input's parts back byte for byte (sequencing).
func TestLawsLayerOrder(t *testing.T) {
	three := vsdxtest.Patched(t, "v8-pages", map[string][2]string{
		"visio/pages/pages.xml": {"</Row></Section></PageSheet>", "</Row><Row IX='2'><Cell N='Name' V='Third'/><Cell N='Color' V='255'/><Cell N='Status' V='0'/><Cell N='Visible' V='1'/><Cell N='Print' V='1'/><Cell N='Active' V='0'/><Cell N='Lock' V='0'/><Cell N='Snap' V='1'/><Cell N='Glue' V='1'/><Cell N='NameUniv' V='Third'/><Cell N='ColorTrans' V='0'/></Row></Section></PageSheet>"},
		"visio/pages/page1.xml": {"<Cell N='LayerMember' V='0;1'/>", "<Cell N='LayerMember' V='2;0'/>"},
	})
	srcs := map[string]string{"v8-three": three}
	for _, fx := range lawFixtureNames {
		srcs[fx] = vsdxtest.Fixture(t, fx)
	}
	tried := 0
	for _, name := range slices.Sorted(maps.Keys(srcs)) {
		src := srcs[name]
		pages, err := lawPages(src)
		if err != nil {
			t.Fatal(err)
		}
		for _, lp := range pages {
			if len(lp.page.Layers) < 2 {
				continue
			}
			tried++
			keep := reversed(len(lp.page.Layers))
			if err := checkLayerOrder(t, src, lp, keep); err != nil {
				t.Errorf("%s %s: reverse refused: %v", name, lp.page.ID, err)
				continue
			}
			if err := checkLayerOrder(t, src, lp, seq(1, len(lp.page.Layers))); err != nil {
				t.Errorf("%s %s: deleting the first layer refused: %v", name, lp.page.ID, err)
			}
			back := filepath.Join(t.TempDir(), "back.vsdx")
			plan := layerOrderPlan(lp.page, keep)
			// The second op names the layers by the indices the first
			// gave them: place i of the reversed list has index i.
			undo := make([]ops.LayerSpec, len(keep))
			for i := range undo {
				ix := len(keep) - 1 - i
				undo[i] = ops.LayerSpec{Index: &ix}
			}
			res, err := Run(src, &ops.Plan{Ops: []ops.Spec{plan, &ops.PageSetSpec{At: lp.page.ID, Layers: &undo}}}, Options{Out: back})
			if err != nil {
				t.Errorf("%s %s: reverse twice: %v", name, lp.page.ID, err)
				continue
			}
			// Every part ends as the input has it, so the plan is a
			// no-op: nothing saved, no parts, the base unchanged and no
			// file written (contract section 4, parts).
			if _, serr := os.Stat(back); res.Saved != "" || len(res.Parts) != 0 || res.NewBase != res.Base || !errors.Is(serr, fs.ErrNotExist) {
				t.Errorf("%s %s: reversing twice changed the drawing: saved %q, parts %v, new_base %s (base %s), stat %v", name, lp.page.ID, res.Saved, res.Parts, res.NewBase, res.Base, serr)
			}
		}
	}
	if tried < 2 {
		t.Errorf("checked %d pages with two or more layers, want V8's page0 and the three-layer page", tried)
	}
}
