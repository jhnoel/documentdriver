package integrity

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestDeletedMarkersShareID checks that Visio's deletion markers for
// master sub-shapes (Del='1', each with ID 4294967295, as in the
// corpus's 60973.vsdx) are not duplicate shape IDs: V2 with the Pair
// instance's two sub-shapes replaced by two markers has no finding,
// while two live shapes sharing an ID still are one.
func TestDeletedMarkersShareID(t *testing.T) {
	path := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/pages/page1.xml": {"<Shape ID='4' Type='Shape' MasterShape='6'/>",
			"<Shape Del='1' MasterShape='6' ID='4294967295'/><Shape Del='1' MasterShape='7' ID='4294967295'/>"},
	})
	findings, err := Check(openPath(t, path))
	if err != nil {
		t.Fatalf("Check: %v", err)
	}
	if len(findings) != 0 {
		t.Errorf("Check = %v, want no finding", findings)
	}
	live := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/pages/page1.xml": {"<Shape ID='4' Type='Shape' MasterShape='6'/>", "<Shape ID='5' Type='Shape' MasterShape='6'/>"},
	})
	findings, err = Check(openPath(t, live))
	if err != nil {
		t.Fatalf("Check: %v", err)
	}
	if got := kindsAt(findings); len(got) != 1 || got[0] != "duplicate-shape-id /visio/pages/page1.xml page0/s5" {
		t.Errorf("Check with two live s5 = %v, want one duplicate-shape-id at page0/s5", got)
	}
}

// openPath opens the drawing at path, closing it when the test ends.
func openPath(t *testing.T, path string) *opc.Package {
	t.Helper()
	pkg, err := opc.Open(path)
	if err != nil {
		t.Fatalf("open %s: %v", path, err)
	}
	t.Cleanup(func() {
		if err := pkg.Close(); err != nil {
			t.Errorf("close %s: %v", path, err)
		}
	})
	return pkg
}
