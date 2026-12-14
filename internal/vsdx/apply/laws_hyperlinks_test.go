package apply

import (
	"fmt"
	"math/rand/v2"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// lawHyperlinks returns the hyperlinks of o in the plan's form, as
// read shows them (every row named), and false when read leaves a
// cell of one out (a boolean that does not parse), which has no
// identity write.
func lawHyperlinks(o *model.Object) ([]ops.HyperlinkSpec, bool) {
	if o.Hyperlinks == nil {
		return []ops.HyperlinkSpec{}, true
	}
	out := make([]ops.HyperlinkSpec, 0, len(*o.Hyperlinks))
	for _, h := range *o.Hyperlinks {
		if len(h.Bad) > 0 {
			return nil, false
		}
		out = append(out, ops.HyperlinkSpec{
			Name: h.Name, Address: h.Address, SubAddress: h.SubAddress, Description: h.Description,
			ExtraInfo: h.ExtraInfo, Frame: h.Frame, SortKey: h.SortKey,
			NewWindow: h.NewWindow, Default: h.Default, Invisible: h.Invisible,
		})
	}
	return out, true
}

// hyperlinksSuite is the hyperlinks suite: object.set hyperlinks on
// every shape, group, connector and picture, its value the list read
// shows ([] for none), varied by changing the first row's address or,
// on a shape with none, adding a row. An instance whose master has
// hyperlinks refuses a varied list (operation_failed), which the
// inverse law counts as a refusal.
func hyperlinksSuite() *laws.Suite[[]ops.HyperlinkSpec] {
	return &laws.Suite[[]ops.HyperlinkSpec]{
		Name: "hyperlinks",
		Read: func(path string) ([]laws.Value[[]ops.HyperlinkSpec], error) {
			pages, err := lawPages(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[[]ops.HyperlinkSpec]
			for _, lp := range pages {
				for _, o := range lp.page.Objects {
					if !lawWritableKind(o.Kind) && o.Kind != model.Picture {
						continue
					}
					links, ok := lawHyperlinks(o)
					if !ok {
						continue
					}
					out = append(out, laws.Value[[]ops.HyperlinkSpec]{Target: laws.Target{Part: lp.part, Addr: o.ID}, V: links})
				}
			}
			return out, nil
		},
		Show: func(v []ops.HyperlinkSpec) string { return fmt.Sprintf("%+v", v) },
		Set: func(t laws.Target, v []ops.HyperlinkSpec) laws.Op {
			links := append([]ops.HyperlinkSpec{}, v...)
			return &ops.ObjectSetSpec{At: t.Addr, Hyperlinks: &links}
		},
		Vary: func(rng *rand.Rand, _ laws.Target, cur []ops.HyperlinkSpec) []ops.HyperlinkSpec {
			address := fmt.Sprintf("https://example.com/law/%d", rng.IntN(10000))
			if len(cur) == 0 {
				return []ops.HyperlinkSpec{{Name: "Row_1", Address: address, Description: "law"}}
			}
			out := append([]ops.HyperlinkSpec{}, cur...)
			if out[0].Address == address {
				address += "/2"
			}
			out[0].Address = address
			return out
		},
		Apply:   lawApply,
		Refused: lawRefused,
		Units:   edit.Units(),
		Owns:    lawOwnsShape,
		Fail:    lawFail,
		Budget:  3,
	}
}

// lawLinkSection is a Hyperlink section of one row, Row_1, holding
// address, as Visio writes the row.
func lawLinkSection(address string) string {
	return `<Section N='Hyperlink'><Row N='Row_1'><Cell N='Description' V='Docs'/><Cell N='Address' V='` + address + `'/>` +
		`<Cell N='SubAddress' V='Page-2'/><Cell N='ExtraInfo' V=''/><Cell N='Frame' V=''/><Cell N='SortKey' V=''/>` +
		`<Cell N='NewWindow' V='1'/><Cell N='Default' V='0'/><Cell N='Invisible' V='0'/></Row></Section>`
}

// TestLawsHyperlinksStored runs the hyperlinks suite on drawings that
// store hyperlinks, which no V fixture does: V1 with a local row on
// s1 (identity writes it back as a no-op; the varied address reads
// back), and V2 with a row on master2, which its instances s1 and s2
// inherit (identity of the inherited list is a no-op; a varied list
// on them is refused, counted as refused). It requires both counts.
func TestLawsHyperlinksStored(t *testing.T) {
	local := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {"<Section N='Character'>", lawLinkSection("https://example.com/v1") + "<Section N='Character'>"},
	})
	inherited := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/masters/master1.xml": {"<Section N='Property'>", lawLinkSection("https://example.com/v2") + "<Section N='Property'>"},
	})
	var rep laws.Report
	hyperlinksSuite().Check(t, local, 27, &rep)
	if rep.InverseOK == 0 {
		t.Errorf("local: %s, want a varied list read back", rep.String())
	}
	var inh laws.Report
	hyperlinksSuite().Check(t, inherited, 28, &inh)
	if inh.InverseRefused == 0 {
		t.Errorf("inherited: %s, want the varied inherited list refused", inh.String())
	}
	t.Logf("local: %s", rep.String())
	t.Logf("inherited: %s", inh.String())
}
