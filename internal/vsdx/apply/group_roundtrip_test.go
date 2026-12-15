package apply

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/ops"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestGroupUngroupRestoresStoredValues checks hunt3 finding 10:
// group.create then group.ungroup of shapes whose group is not turned
// or flipped gives back each member's stored place cells byte for
// byte, so the page part is the input's. V4's s10 is moved to PinX
// 3.631840585988066, PinY 3.09375 (60489.vsdx's group s111, whose
// round trip through floats came back as 3.6318405859880665 and
// 3.093749999999999), and to PinX 1.34364244112401, PinY 4.95435087
// (values whose offset from the group's corner does not survive a
// float subtraction), and grouped with s20, in both member orders.
func TestGroupUngroupRestoresStoredValues(t *testing.T) {
	for _, pin := range [][2]string{
		{"3.631840585988066", "3.09375"},
		{"1.34364244112401", "4.95435087"},
	} {
		path := vsdxtest.Patched(t, "v4-groups", map[string][2]string{
			"visio/pages/page1.xml": {"<Cell N='PinX' V='4'/><Cell N='PinY' V='5'/>", "<Cell N='PinX' V='" + pin[0] + "'/><Cell N='PinY' V='" + pin[1] + "'/>"},
		})
		in := string(partBytes(t, path, "visio/pages/page1.xml"))
		for _, members := range []string{
			`["page0/s10","page0/s20"]`,
			`["page0/s20","page0/s10"]`,
		} {
			out := applyPage(t, path, in, `{"ops":[{"op":"group.create","at":`+members+`,"as":"g"},{"op":"group.ungroup","at":"$g"}]}`)
			if out != in {
				t.Errorf("%v %s: group then ungroup changed the page part:\n%s", pin, members, firstDiff(in, out))
			}
		}
	}
}

// firstDiff returns the text around the first byte where a and b
// differ.
func firstDiff(a, b string) string {
	i := 0
	for i < len(a) && i < len(b) && a[i] == b[i] {
		i++
	}
	lo := max(0, i-80)
	return "in:  ..." + a[lo:min(len(a), i+80)] + "\nout: ..." + b[lo:min(len(b), i+80)]
}

// applyPage applies planText to path and returns the output's page1
// part. A save that writes nothing (the contract's no-op rule) leaves
// the input's page part in, which it returns.
func applyPage(t *testing.T, path, in, planText string) string {
	t.Helper()
	parsed, errs := ops.ParsePlan([]byte(planText))
	if len(errs) != 0 || parsed == nil {
		t.Fatalf("plan %s: parse errors %v", planText, errs)
	}
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if _, err := Run(path, parsed, Options{Out: out}); err != nil {
		t.Fatalf("plan %s: apply: %v", planText, err)
	}
	if _, err := os.Stat(out); errors.Is(err, fs.ErrNotExist) {
		return in
	}
	return string(partBytes(t, out, "visio/pages/page1.xml"))
}
