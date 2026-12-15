package ops

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/repo"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// TestTextShapeOfGroupMaster checks that textShapeOf gives a sub-shape
// of a group instance its group's Master, so its master-inherited
// cells and text resolve: fixture V2's group s3 (Master 3) holds s4
// (MasterShape 6) and s5 (MasterShape 7), which store no Master. (The
// review note that it does not was checked on the corpus: all 583
// sub-shapes of instances in VSDX_CORPUS pages get their Master.)
func TestTextShapeOfGroupMaster(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	b, err := os.ReadFile(filepath.Join(root, "testdata", "vsdx", "v2-master", "visio", "pages", "page1.xml"))
	if err != nil {
		t.Fatal(err)
	}
	d, err := tree.Parse(b)
	if err != nil {
		t.Fatal(err)
	}
	want := map[string]uint32{"1": 2, "2": 2, "3": 3, "4": 3, "5": 3}
	got := map[string]uint32{}
	d.Root().Walk(func(n *tree.Node) bool {
		if n.Kind() == tree.ElementNode && n.Local() == vsd.ElemShape {
			id, _ := n.Attr("ID")
			if sh := textShapeOf(n); sh.HasMaster {
				got[id] = sh.Master
			}
		}
		return true
	})
	for id, m := range want {
		if got[id] != m {
			t.Errorf("textShapeOf(s%s).Master = %d (present %v), want %d", id, got[id], got[id] != 0, m)
		}
	}
}
