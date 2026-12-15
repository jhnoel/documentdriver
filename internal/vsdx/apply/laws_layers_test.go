package apply

import (
	"fmt"
	"math/rand/v2"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// lawLayers returns the layers of page p in page.set's form, as read
// shows them: id, name, index, the three booleans and the colour of
// each (nil when read shows none).
func lawLayers(p *model.Page) []ops.LayerSpec {
	out := make([]ops.LayerSpec, 0, len(p.Layers))
	for _, l := range p.Layers {
		ix, name, visible, printLayer, lock := l.Index, l.Name, l.Visible, l.Print, l.Lock
		spec := ops.LayerSpec{ID: l.ID, Index: &ix, Name: &name, Visible: &visible, Print: &printLayer, Lock: &lock}
		if l.Color != "" {
			spec.Color = &ops.LayerColorSpec{Hex: l.Color}
			if l.HasTransparency {
				spec.Color.Transparency = l.Transparency
			}
		}
		out = append(out, spec)
	}
	return out
}

// showLayerColor formats a layer colour for the laws: "none" for nil
// or "none" (read shows no colour for either), else the colour and
// its transparency as read prints it (geom.FormatNum).
func showLayerColor(c *ops.LayerColorSpec) string {
	if c == nil || c.None {
		return "none"
	}
	return c.Hex + "/" + geom.FormatNum(c.Transparency)
}

// showLayers formats page layers for the laws: each layer's name and
// booleans in order. The index is left out: a layer the inverse law
// adds has none in the plan and reads back with the next one; the
// unit tests check indices.
func showLayers(v []ops.LayerSpec) string {
	var b strings.Builder
	for _, l := range v {
		name := ""
		if l.Name != nil {
			name = *l.Name
		}
		fmt.Fprintf(&b, "[%q v=%v p=%v l=%v c=%s]", name, lawFlag(l.Visible, true), lawFlag(l.Print, true), lawFlag(l.Lock, false), showLayerColor(l.Color))
	}
	return b.String()
}

// lawFlag returns *b, or def when b is nil (a new layer's default).
func lawFlag(b *bool, def bool) bool {
	if b == nil {
		return def
	}
	return *b
}

// pageLayersSuite is the page layers suite: page.set layers on every
// page, its value the list read shows ([] for a page with none),
// varied by toggling the first layer's visible or, on a page with
// none, adding a layer.
func pageLayersSuite() *laws.Suite[[]ops.LayerSpec] {
	return &laws.Suite[[]ops.LayerSpec]{
		Name: "page-layers",
		Read: func(path string) ([]laws.Value[[]ops.LayerSpec], error) {
			pages, err := lawPages(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[[]ops.LayerSpec]
			for _, lp := range pages {
				out = append(out, laws.Value[[]ops.LayerSpec]{Target: laws.Target{Part: lp.pagesPart, Addr: lp.page.ID}, V: lawLayers(lp.page)})
			}
			return out, nil
		},
		Show: showLayers,
		Set: func(t laws.Target, v []ops.LayerSpec) laws.Op {
			layers := append([]ops.LayerSpec{}, v...)
			return &ops.PageSetSpec{At: t.Addr, Layers: &layers}
		},
		Vary: func(rng *rand.Rand, _ laws.Target, cur []ops.LayerSpec) []ops.LayerSpec {
			if len(cur) == 0 {
				name := fmt.Sprintf("Law %d", rng.IntN(10000))
				return []ops.LayerSpec{{Name: &name}}
			}
			out := append([]ops.LayerSpec{}, cur...)
			flipped := !lawFlag(out[0].Visible, true)
			out[0].Visible = &flipped
			return out
		},
		Apply:   lawApply,
		Refused: lawRefused,
		Units:   edit.Units(),
		Owns:    lawOwnsPage,
		Fail:    lawFail,
		Budget:  3,
	}
}

// pageLayerColorSuite is the layer colour suite: page.set layers on
// every page, its value the list read shows ([] for a page with
// none), varied by giving the first layer a colour (with a
// transparency) other than the one it shows or, on a page with none,
// adding a coloured layer. The write changes only the page's Layer
// rows in pages.xml.
func pageLayerColorSuite() *laws.Suite[[]ops.LayerSpec] {
	s := pageLayersSuite()
	s.Name = "page-layer-color"
	s.Vary = func(rng *rand.Rand, _ laws.Target, cur []ops.LayerSpec) []ops.LayerSpec {
		c := &ops.LayerColorSpec{Hex: fmt.Sprintf("#%06X", rng.IntN(1<<24)), Transparency: float64(rng.IntN(101))}
		if len(cur) == 0 {
			name := fmt.Sprintf("Law %d", rng.IntN(10000))
			return []ops.LayerSpec{{Name: &name, Color: c}}
		}
		out := append([]ops.LayerSpec{}, cur...)
		if showLayerColor(out[0].Color) == showLayerColor(c) {
			c.Transparency = float64((int(c.Transparency) + 50) % 101)
		}
		out[0].Color = c
		return out
	}
	return s
}

// objectLayersSuite is the object layers suite: object.set layers on
// every object of a page that has layers, its value the layers read
// shows, varied by taking the object off the page's first layer or
// putting it on it (Read records each page's first layer for Vary). A
// container refuses (operation_failed), which the inverse law counts
// as a refusal.
func objectLayersSuite() *laws.Suite[[]string] {
	first := map[string]string{} // page address -> its first layer
	return &laws.Suite[[]string]{
		Name: "object-layers",
		Read: func(path string) ([]laws.Value[[]string], error) {
			pages, err := lawPages(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[[]string]
			for _, lp := range pages {
				if len(lp.page.Layers) == 0 {
					continue
				}
				first[lp.page.ID] = lp.page.Layers[0].ID
				for _, o := range lp.page.Objects {
					out = append(out, laws.Value[[]string]{Target: laws.Target{Part: lp.part, Addr: o.ID}, V: append([]string{}, o.Layers...)})
				}
			}
			return out, nil
		},
		Show: func(v []string) string {
			s := slices.Clone(v)
			slices.Sort(s)
			return strings.Join(s, ";")
		},
		Set: func(t laws.Target, v []string) laws.Op {
			layers := append([]string{}, v...)
			return &ops.ObjectSetSpec{At: t.Addr, Layers: &layers}
		},
		Vary: func(_ *rand.Rand, t laws.Target, cur []string) []string {
			page, _, _ := strings.Cut(t.Addr, "/")
			layer := first[page]
			if i := slices.Index(cur, layer); i >= 0 {
				return slices.Delete(slices.Clone(cur), i, i+1)
			}
			return append(slices.Clone(cur), layer)
		},
		Apply:   lawApply,
		Refused: lawRefused,
		Units:   edit.Units(),
		Owns:    lawOwnsShape,
		Fail:    lawFail,
		Budget:  3,
	}
}

// TestLawsLayersInherited runs the object layers suite on V2 with a
// layer on page0 and LayerMember 0 on master2's shape, which the
// instances s1 and s2 inherit: identity of the inherited membership
// writes nothing, and a varied one is stored on the instance and
// reads back. It requires read-back values.
func TestLawsLayersInherited(t *testing.T) {
	layer := `<Section N='Layer'><Row IX='0'><Cell N='Name' V='Flowchart'/><Cell N='Color' V='255'/><Cell N='Status' V='0'/><Cell N='Visible' V='1'/><Cell N='Print' V='1'/><Cell N='Active' V='0'/><Cell N='Lock' V='0'/><Cell N='Snap' V='1'/><Cell N='Glue' V='1'/><Cell N='NameUniv' V='Flowchart'/><Cell N='ColorTrans' V='0'/></Row></Section>`
	src := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/pages/pages.xml":     {"<Cell N='DrawingScaleType' V='0'/></PageSheet>", "<Cell N='DrawingScaleType' V='0'/>" + layer + "</PageSheet>"},
		"visio/masters/master1.xml": {"<Cell N='FlipY' V='0'/>", "<Cell N='FlipY' V='0'/><Cell N='LayerMember' V='0'/>"},
	})
	var rep laws.Report
	objectLayersSuite().Check(t, src, 29, &rep)
	if rep.InverseOK == 0 {
		t.Errorf("%s, want a varied inherited membership read back", rep.String())
	}
	var page laws.Report
	pageLayersSuite().Check(t, src, 30, &page)
	if page.InverseOK == 0 {
		t.Errorf("page: %s, want a varied layer list read back", page.String())
	}
	t.Logf("objects: %s", rep.String())
	t.Logf("page: %s", page.String())
}
