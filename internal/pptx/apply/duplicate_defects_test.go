package apply

import (
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestDuplicateCarriesInputDefect is the pptx row of ruling C17: a copy
// carries what its source holds, defects of the input included.
// Connector slide1/s61 of the diagram deck is glued to an id that is
// not on the slide (a dangling-glue hazard in the input);
// object.duplicate of it applies, and the copy keeps that glue, so the
// result reports dangling-glue on the copy's address.
//
// Not asserted: C17's "new false, its detail naming the source". pptx
// marks a hazard new by kind and id (plan.MarkNew), and the copy's id
// is new, so today the copy's hazard is new true with the finding's
// own detail. That is reported to the designer as a finding (T35), not
// fixed here.
func TestDuplicateCarriesInputDefect(t *testing.T) {
	path := testdeck.Diagram(t)
	out := filepath.Join(t.TempDir(), "out.pptx")
	res, err := Run(path, []byte(`{"ops": [{"op": "object.duplicate", "at": "slide1/s61", "as": "c"}]}`), Options{Out: out})
	if err != nil {
		t.Fatalf("duplicate of a connector with dangling glue: %v", err)
	}
	cp := res.Aliases["c"]
	if cp == "" || cp == "slide1/s61" {
		t.Fatalf("aliases %v: want the copy's address", res.Aliases)
	}
	var found bool
	for _, h := range res.Hazards {
		if h.Kind == "dangling-glue" && h.ID == cp {
			found = true
		}
	}
	if !found {
		t.Errorf("hazards %+v: want dangling-glue on the copy %s", res.Hazards, cp)
	}
}
