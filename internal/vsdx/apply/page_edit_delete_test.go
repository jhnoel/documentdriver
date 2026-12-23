package apply

import (
	"bytes"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestCellsWrittenThenPageDeleted checks that writing cells of a page's
// shapes and then deleting the page gives the file that deleting the page
// alone gives.
func TestCellsWrittenThenPageDeleted(t *testing.T) {
	src := vsdxtest.Fixture(t, "v8-pages")
	apply := func(plan string) []byte {
		t.Helper()
		p, errs := ops.ParsePlan([]byte(plan))
		if len(errs) != 0 {
			t.Fatal(errs)
		}
		out := filepath.Join(t.TempDir(), "out.vsdx")
		if _, err := Run(src, p, Options{Out: out}); err != nil {
			t.Fatalf("%s: %v", plan, err)
		}
		b, err := os.ReadFile(out)
		if err != nil {
			t.Fatal(err)
		}
		return b
	}
	want := apply(`{"ops":[{"op":"page.delete","at":"page0"}]}`)
	for _, edit := range []string{
		`{"op":"object.move","at":"page0/s1","dx":10,"dy":10}`,
		`{"op":"object.set","at":"page0/s1","box":[20,20,60,40]}`,
	} {
		if got := apply(`{"ops":[` + edit + `,{"op":"page.delete","at":"page0"}]}`); !bytes.Equal(got, want) {
			t.Errorf("%s then page.delete differs from page.delete alone", edit)
		}
	}
}
