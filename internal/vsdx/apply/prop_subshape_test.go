package apply

import (
	"encoding/json"
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// subShapePropFixture builds V2 with a shape data row Row_1 (a string
// "0") on the Right sub-shape of master3 (its shape 7), which the
// group instance page0/s3 holds as page0/s5 (MasterShape 7, no Master
// of its own), so read shows page0/s5/prop:Row_1 inherited, as
// dave-howard-vsdx test_master_multiple_child_shapes.vsdx does.
func subShapePropFixture(t *testing.T) string {
	t.Helper()
	return vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/masters/master2.xml": {"<Cell N='FillForegnd' V='4'/></Shape>",
			"<Cell N='FillForegnd' V='4'/><Section N='Property'><Row N='Row_1'><Cell N='Value' V='0'/><Cell N='Label' V='Row 1'/><Cell N='Type' V='0'/></Row></Section></Shape>"},
	})
}

// TestLawsPropSubShape runs the prop suite on the sub-shape fixture
// (hunt finding 6: prop.set on page0/s5/prop:Row_1, an address read
// prints, was not_found because the edit layer did not carry the
// group instance's master to the sub-shape). Identity is a no-op and
// a varied value reads back as a local override; it requires the
// row to be a target that was not refused.
func TestLawsPropSubShape(t *testing.T) {
	src := subShapePropFixture(t)
	data, err := os.ReadFile(src)
	if err != nil {
		t.Fatal(err)
	}
	b, err := read.Page(data, "B", "page0", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	var page struct {
		Objects []struct {
			ID    string `json:"id"`
			Props []struct {
				ID string `json:"id"`
			} `json:"props"`
		} `json:"objects"`
	}
	if err := json.Unmarshal(b, &page); err != nil {
		t.Fatal(err)
	}
	shown := false
	for _, o := range page.Objects {
		for _, p := range o.Props {
			shown = shown || p.ID == "page0/s5/prop:Row_1"
		}
	}
	if !shown {
		t.Fatalf("read does not show page0/s5/prop:Row_1: %s", b)
	}
	var rep laws.Report
	propSuite().Check(t, src, 41, &rep)
	if rep.InverseOK == 0 {
		t.Errorf("%s, want the sub-shape row's varied value read back", rep.String())
	}
	t.Logf("%s", rep.String())
}

// TestPropDeleteSubShape checks prop.delete on the inherited
// sub-shape row: it is accepted (as on a top-level instance: the row
// is hidden with a Del row) and read no longer shows it.
func TestPropDeleteSubShape(t *testing.T) {
	src := subShapePropFixture(t)
	p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"prop.delete","at":"page0/s5/prop:Row_1"}]}`))
	if len(errs) > 0 {
		t.Fatal(errs)
	}
	out := t.TempDir() + "/out.vsdx"
	res, err := Run(src, p, Options{Out: out})
	if err != nil {
		t.Fatalf("prop.delete: %v", err)
	}
	if len(res.Deleted) != 1 || res.Deleted[0] != "page0/s5/prop:Row_1" {
		t.Errorf("deleted = %v, want [page0/s5/prop:Row_1]", res.Deleted)
	}
	data, err := os.ReadFile(out)
	if err != nil {
		t.Fatal(err)
	}
	b, err := read.Page(data, "B", "page0", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(string(b), "page0/s5/prop:Row_1") {
		t.Errorf("read still shows the deleted row: %s", b)
	}
}
