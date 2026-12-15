package apply

import (
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestCreatedShapeHazards holds ruling C21 for shapes the plan makes
// fresh: new is true when the output has an occurrence of the fault
// that the input did not have; a hazard on an input shape the plan
// kept, moved or grouped is judged by its kind and address. In vsdx a
// fresh shape never takes the address of a shape the plan deleted
// (ruling D11: a new ID is above every ID held or named, including IDs
// held earlier in the plan), so the first row, once "a fresh shape at a
// deleted off-page shape's address", now asserts that the fresh shape
// gets its own address and the deleted one keeps no hazard (ruling
// C-batch3-7); C21's reused-address case is held by plan.MarkNew's test.
// Each row gives the exact set of off-page hazards wanted, by id:
// whether new.
func TestCreatedShapeHazards(t *testing.T) {
	offPage := []float64{100, -400} // a pin above the top of the page
	for _, tc := range []struct {
		name  string
		path  func(*testing.T) string
		specs []ops.Spec
		want  map[string]bool
		// deleted is the result's deleted list.
		deleted []string
	}{
		// page0/s2 is off the page in the input; it is deleted and a
		// fresh shape, off the page too, takes ID 3, above the ID the
		// plan deleted.
		{"a fresh shape after a deleted off-page shape", offPageSecond,
			[]ops.Spec{&ops.ObjectDeleteSpec{At: "page0/s2"}, &ops.ObjectAddSpec{At: "page0", Geom: "rect", Pin: offPage, As: "f"}},
			map[string]bool{"page0/s3": true}, []string{"page0/s2"}},
		// The same, with page0/s1 untouched off the page: its hazard is
		// the input's.
		{"an untouched off-page shape beside a fresh one", offPageV1,
			[]ops.Spec{&ops.ObjectAddSpec{At: "page0", Geom: "rect", Pin: offPage}},
			map[string]bool{"page0/s1": false, "page0/s2": true}, []string{}},
		// An input shape moved off the page gains the fault.
		{"an input shape moved off the page", offPageSecond,
			[]ops.Spec{&ops.ObjectMoveSpec{At: "page0/s1", DY: -500}},
			map[string]bool{"page0/s1": true, "page0/s2": false}, []string{}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			res, err := Run(tc.path(t), &ops.Plan{Ops: tc.specs}, Options{Out: filepath.Join(t.TempDir(), "out.vsdx")})
			if err != nil {
				t.Fatalf("apply: %v", err)
			}
			got := hazardsOf(res, "off-page")
			if len(got) != len(tc.want) {
				t.Errorf("off-page hazards %+v, want ids %v", res.Hazards, tc.want)
			}
			if !slices.Equal(res.Deleted, tc.deleted) {
				t.Errorf("deleted %q, want %q", res.Deleted, tc.deleted)
			}
			for id, isNew := range tc.want {
				h, ok := got[id]
				if !ok {
					t.Errorf("no off-page hazard at %s in %+v", id, res.Hazards)
					continue
				}
				if h.New != isNew {
					t.Errorf("%s: new %v, want %v", id, h.New, isNew)
				}
				if strings.Contains(h.Detail, "; copied from ") {
					t.Errorf("%s: detail %q names a source, want none", id, h.Detail)
				}
			}
		})
	}
}

// TestGroupedInputHazard: grouping keeps an input shape's address and
// its fault. In fixture V5 connector page0/s4 is glued to shape 9,
// which is not on the page (dangling-glue in the input); group.create
// of s4 and s5 makes the group fresh, not the connectors moved into
// it, so s4's hazard is the input's: new false.
func TestGroupedInputHazard(t *testing.T) {
	res, err := Run(vsdxtest.Fixture(t, "v5-glue"), &ops.Plan{Ops: []ops.Spec{
		&ops.GroupCreateSpec{At: []string{"page0/s4", "page0/s5"}},
	}}, Options{Out: filepath.Join(t.TempDir(), "out.vsdx")})
	if err != nil {
		t.Fatalf("apply: %v", err)
	}
	h, ok := hazardsOf(res, "dangling-glue")["page0/s4"]
	if !ok {
		t.Fatalf("hazards %+v: want dangling-glue on page0/s4", res.Hazards)
	}
	if h.New {
		t.Errorf("hazard %+v: want new false on a grouped input connector", h)
	}
}
