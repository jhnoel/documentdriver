package apply

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
)

// TestNoOpWithOut: a plan that changes nothing writes nothing, -o
// included (contract §3 and §5): no output file appears, saved is
// absent, parts is empty and new_base equals base, which is how a
// caller tells that the input is still the document (hunt3 #9).
func TestNoOpWithOut(t *testing.T) {
	path := pptxtest.Deck(t, pptxtest.MergedTableSlide())
	out := filepath.Join(t.TempDir(), "out.pptx")
	res, err := Run(path, []byte(`{"ops":[{"op":"row.insert","at":"slide1/s3/row:1","position":"after"},{"op":"row.delete","at":"slide1/s3/row:2"}]}`), Options{Out: out})
	if err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(out); !os.IsNotExist(err) {
		t.Errorf("a no-op created %s (%v)", out, err)
	}
	if res.Saved != "" || len(res.Parts) != 0 || res.NewBase != res.Base {
		t.Errorf("saved %q, parts %v, new_base %s, base %s", res.Saved, res.Parts, res.NewBase, res.Base)
	}
}
