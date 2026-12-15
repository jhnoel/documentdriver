package apply

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestShapeIDsExhausted checks that an op needing a new shape ID on a
// page whose IDs are used up is refused as a document limit, not a
// tool bug: new IDs are the page's largest plus one (contract,
// object.duplicate), so a page holding ID 4294967295 (the largest a
// 32-bit ID can be; 60973.vsdx pages 2 and 3 do) has none, and a copy
// needing more IDs than are left above the largest has too few. Each
// is operation_failed at ops[0] naming the page and its highest ID,
// and writes no out file.
func TestShapeIDsExhausted(t *testing.T) {
	full := vsdxtest.Patched(t, "v3-styles", map[string][2]string{
		"visio/pages/page1.xml": {"<Shape ID='4'", "<Shape ID='4294967295'"},
	})
	nearly := vsdxtest.Patched(t, "v4-groups", map[string][2]string{
		"visio/pages/page1.xml": {"<Shape ID='21'", "<Shape ID='4294967294'"},
	})
	for _, c := range []struct {
		name, path, plan, highest string
	}{
		{"group.create", full, `{"ops":[{"op":"group.create","at":["page0/s1","page0/s2"]}]}`, "4294967295"},
		{"object.add geom", full, `{"ops":[{"op":"object.add","at":"page0","geom":"rect","pin":[100,100]}]}`, "4294967295"},
		{"object.add connector", full, `{"ops":[{"op":"object.add","at":"page0","kind":"connector","from":[10,10],"to":[100,100]}]}`, "4294967295"},
		{"object.duplicate", full, `{"ops":[{"op":"object.duplicate","at":"page0/s1"}]}`, "4294967295"},
		{"object.duplicate group past the limit", nearly, `{"ops":[{"op":"object.duplicate","at":"page0/s20"}]}`, "4294967294"},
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
			if ce.Code != cli.CodeOperationFailed || ce.Path != "ops[0]" {
				t.Errorf("got %s at %q (%s), want operation_failed at ops[0]", ce.Code, ce.Path, ce.Message)
			}
			for _, want := range []string{"page0 has no free shape ID", "its highest shape ID is " + c.highest} {
				if !strings.Contains(ce.Message, want) {
					t.Errorf("message %q, want it to contain %q", ce.Message, want)
				}
			}
			if _, statErr := os.Stat(out); !errors.Is(statErr, os.ErrNotExist) {
				t.Error("a refused op wrote its out file")
			}
		})
	}
}
