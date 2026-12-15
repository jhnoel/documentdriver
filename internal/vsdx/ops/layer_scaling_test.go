package ops

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// layeredGenerated returns vsdxtest.Generated(n) with two layers on
// page0 (A index 0, B index 1) and every rectangle on both
// (LayerMember "0;1"), so reversing the layers rewrites n
// memberships.
func layeredGenerated(t testing.TB, n int) string {
	t.Helper()
	parts, err := laws.Parts(vsdxtest.Generated(t, n))
	if err != nil {
		t.Fatal(err)
	}
	row := func(ix, name string) string {
		return `<Row IX='` + ix + `'><Cell N='Name' V='` + name + `'/><Cell N='Color' V='255'/><Cell N='Status' V='0'/><Cell N='Visible' V='1'/><Cell N='Print' V='1'/><Cell N='Active' V='0'/><Cell N='Lock' V='0'/><Cell N='Snap' V='1'/><Cell N='Glue' V='1'/><Cell N='NameUniv' V='` + name + `'/><Cell N='ColorTrans' V='0'/></Row>`
	}
	pages := string(parts["/visio/pages/pages.xml"])
	section := "<Section N='Layer'>" + row("0", "A") + row("1", "B") + "</Section>"
	if pages = strings.Replace(pages, "<Cell N='DrawingScaleType' V='0'/></PageSheet>", "<Cell N='DrawingScaleType' V='0'/>"+section+"</PageSheet>", 1); !strings.Contains(pages, section) {
		t.Fatal("no page sheet end in the generated pages.xml")
	}
	parts["/visio/pages/pages.xml"] = []byte(pages)
	page := string(parts["/visio/pages/page1.xml"])
	parts["/visio/pages/page1.xml"] = []byte(strings.ReplaceAll(page, "Master='2'><Cell N='PinX'", "Master='2'><Cell N='LayerMember' V='0;1'/><Cell N='PinX'"))
	members := []opc.ZipMember{{Name: "[Content_Types].xml", Body: string(parts["/[Content_Types].xml"])}}
	for name, body := range parts {
		if name != "/[Content_Types].xml" {
			members = append(members, opc.ZipMember{Name: strings.TrimPrefix(name, "/"), Body: string(body)})
		}
	}
	data, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), fmt.Sprintf("layered-%d.vsdx", n))
	if err := os.WriteFile(path, data, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// reverseLayers is page.set layers listing layers 1 and 0, in that
// order.
func reverseLayers() []LayerSpec {
	one, zero := 1, 0
	return []LayerSpec{{Index: &one}, {Index: &zero}}
}

// TestLayerRenumberGenerated checks that reversing the layers of
// layeredGenerated(100) rewrites the membership of all 100
// rectangles ("1;0"), so the scaling row below measures real
// rewrites.
func TestLayerRenumberGenerated(t *testing.T) {
	w, err := edit.Begin(layeredGenerated(t, 100))
	if err != nil {
		t.Fatal(err)
	}
	defer w.Tx().Rollback()
	lc, err := setPageLayers(w, inherit.New(w.Doc()), "page0", reverseLayers())
	wrote := lc.wrote
	if err != nil || !wrote {
		t.Fatalf("setPageLayers = %v, %v", wrote, err)
	}
	writes, err := memberRewrites(w, inherit.New(w.Doc()), "page0", map[int]int{0: 1, 1: 0}, nil, 2)
	if err != nil {
		t.Fatal(err)
	}
	if len(writes) != 100 || writes[0].value != "0;1" {
		t.Errorf("after the reverse, reversing again would rewrite %d memberships (first %+v), want 100 back to 0;1", len(writes), writes[:min(1, len(writes))])
	}
	if err := w.Verify(); err != nil {
		t.Fatal(err)
	}
}

// TestScalingLayerRenumber checks the renumbering scaling row:
// reversing the two layers of layeredGenerated(N) and (4N), which
// rewrites every rectangle's LayerMember, allocates at most 5.5
// times as much (laws.Scales): the page is walked once and each
// membership written once, never a walk per shape; the time ratio is
// at most 8 (laws.TimeScales).
func TestScalingLayerRenumber(t *testing.T) {
	setup := func(n int) (func() error, error) {
		src := layeredGenerated(t, n)
		return func() error {
			w, err := edit.Begin(src)
			if err != nil {
				return err
			}
			defer w.Tx().Rollback()
			if _, err := setPageLayers(w, inherit.New(w.Doc()), "page0", reverseLayers()); err != nil {
				return err
			}
			return w.Verify()
		}, nil
	}
	laws.Scales(t, "vsdx layer renumber shapes", setup)
	laws.TimeScales(t, "vsdx layer renumber shapes", setup)
}
