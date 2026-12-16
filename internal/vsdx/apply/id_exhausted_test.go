package apply

import (
	"errors"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestShapeIDsExhausted checks that an op needing a new shape ID on a
// page whose IDs are used up is refused as a document limit, not a
// tool bug: new IDs are above every ID the page holds or names
// (contract, object.duplicate; ruling D11), so a page holding ID
// 4294967295 (the largest a 32-bit ID can be) in a live shape has
// none (no corpus page does: 60973.vsdx holds it only in deleted
// sub-shape markers, which hold no ID; TestShapeIDLimitCorpus), and a copy
// needing more IDs than are left above the largest has too few. Each
// is operation_failed at ops[0] naming the page, its highest ID and
// the shape that holds it (D11), and writes no out file.
func TestShapeIDsExhausted(t *testing.T) {
	full := vsdxtest.Patched(t, "v3-styles", map[string][2]string{
		"visio/pages/page1.xml": {"<Shape ID='4'", "<Shape ID='4294967295'"},
	})
	nearly := vsdxtest.Patched(t, "v4-groups", map[string][2]string{
		"visio/pages/page1.xml": {"<Shape ID='21'", "<Shape ID='4294967294'"},
	})
	for _, c := range []struct {
		name, path, plan, want string
	}{
		{"group.create", full, `{"ops":[{"op":"group.create","at":["page0/s1","page0/s2"]}]}`, "page0 has no shape ID above 4294967295 (held by page0/s4294967295)"},
		{"object.add geom", full, `{"ops":[{"op":"object.add","at":"page0","geom":"rect","pin":[100,100]}]}`, "page0 has no shape ID above 4294967295 (held by page0/s4294967295)"},
		{"object.add connector", full, `{"ops":[{"op":"object.add","at":"page0","kind":"connector","from":[10,10],"to":[100,100]}]}`, "page0 has no shape ID above 4294967295 (held by page0/s4294967295)"},
		{"object.duplicate", full, `{"ops":[{"op":"object.duplicate","at":"page0/s1"}]}`, "page0 has no shape ID above 4294967295 (held by page0/s4294967295)"},
		{"object.duplicate group past the limit", nearly, `{"ops":[{"op":"object.duplicate","at":"page0/s20"}]}`, "page0 has no 2 shape IDs above 4294967294 (held by page0/s4294967294)"},
	} {
		t.Run(c.name, func(t *testing.T) {
			parsed, errs := ops.ParsePlan([]byte(c.plan))
			if len(errs) != 0 {
				t.Fatalf("plan: %v", errs)
			}
			out := filepath.Join(t.TempDir(), "out.vsdx")
			_, err := Run(c.path, parsed, Options{Out: out})
			ce, ok := errors.AsType[*cli.Error](err)
			if !ok {
				t.Fatalf("error %v, want a *cli.Error", err)
			}
			if ce.Code != cli.CodeOperationFailed || ce.Path != "ops[0]" || ce.Message != c.want {
				t.Errorf("got %s at %q: %q, want operation_failed at ops[0]: %q", ce.Code, ce.Path, ce.Message, c.want)
			}
			if _, statErr := os.Stat(out); !errors.Is(statErr, os.ErrNotExist) {
				t.Error("a refused op wrote its out file")
			}
		})
	}
}
