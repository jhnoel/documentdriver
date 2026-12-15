package apply

import (
	"bytes"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// The tests here hold ruling C21 for the read-model hazards of vsdx
// object.duplicate: a hazard on a copy is new (the output has an
// occurrence the input did not), and when the copy's source has the
// same kind in the input, its detail ends by naming that source.

// copiedSuffix is the detail suffix of a hazard on a copy whose source
// has the same kind in the input.
func copiedSuffix(source string) string {
	return "; copied from " + source + ", which has it in the input"
}

// offPageV1 is fixture V1 with its one shape, page0/s1, moved above
// the top of the page: an off-page hazard at page0/s1 in the input.
func offPageV1(t *testing.T) string {
	t.Helper()
	return vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {"<Cell N='PinY' V='9'/>", "<Cell N='PinY' V='12'/>"},
	})
}

// offPageSecond is fixture V1 with a second shape, page0/s2, above the
// top of the page after its on-page page0/s1: an off-page hazard at
// page0/s2 in the input.
func offPageSecond(t *testing.T) string {
	t.Helper()
	return vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {"</Shape></Shapes>", "</Shape><Shape ID='2' Type='Shape'><Cell N='PinX' V='2'/><Cell N='PinY' V='12'/><Cell N='Width' V='1'/><Cell N='Height' V='0.5'/><Cell N='LocPinX' V='0.5'/><Cell N='LocPinY' V='0.25'/><Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/></Shape></Shapes>"},
	})
}

// hazardsOf returns res's hazards of kind by id.
func hazardsOf(res *plan.Result, kind string) map[string]plan.Hazard {
	out := map[string]plan.Hazard{}
	for _, h := range res.Hazards {
		if h.Kind == kind {
			out[h.ID] = h
		}
	}
	return out
}

// TestDuplicateReadHazards: the off-page hazard of a duplicated shape.
// Each row gives the hazards wanted, by id: whether new, and the
// source the detail ends by naming ("" for no suffix).
func TestDuplicateReadHazards(t *testing.T) {
	type want struct {
		isNew  bool
		source string
	}
	for _, tc := range []struct {
		name  string
		path  func(*testing.T) string
		specs []ops.Spec
		want  map[string]want
	}{
		{"an off-page shape duplicated", func(t *testing.T) string { return offPageV1(t) },
			[]ops.Spec{dup("page0/s1", "")},
			map[string]want{"page0/s1": {false, ""}, "page0/s2": {true, "page0/s1"}}},
		{"a copy of the copy", func(t *testing.T) string { return offPageV1(t) },
			[]ops.Spec{dup("page0/s1", "a"), dup("$a", "")},
			map[string]want{"page0/s1": {false, ""}, "page0/s2": {true, "page0/s1"}, "page0/s3": {true, "page0/s1"}}},
		{"a clean copy moved off the page", func(t *testing.T) string { return vsdxtest.Fixture(t, "v1-minimal") },
			[]ops.Spec{dup("page0/s1", "a"), &ops.ObjectMoveSpec{At: "$a", DY: -500}},
			map[string]want{"page0/s2": {true, ""}}},
		// The copy never takes the ID of the deleted off-page shape
		// (ruling D11: new IDs are above every ID held earlier in the
		// plan), so it is page0/s3, and the deleted page0/s2 keeps no
		// hazard; the copy's hazard is new and its source never had it.
		// Ruling C-batch3-7 rewrote this row, which asserted the copy
		// at page0/s2.
		{"a clean copy after a deleted off-page shape", offPageSecond,
			[]ops.Spec{&ops.ObjectDeleteSpec{At: "page0/s2"}, dup("page0/s1", "a"), &ops.ObjectMoveSpec{At: "$a", DY: -500}},
			map[string]want{"page0/s3": {true, ""}}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			out := filepath.Join(t.TempDir(), "out.vsdx")
			res, err := Run(tc.path(t), &ops.Plan{Ops: tc.specs}, Options{Out: out})
			if err != nil {
				t.Fatalf("apply: %v", err)
			}
			got := hazardsOf(res, "off-page")
			if len(got) != len(tc.want) {
				t.Fatalf("off-page hazards %+v, want ids %v", res.Hazards, tc.want)
			}
			for id, w := range tc.want {
				h, ok := got[id]
				if !ok {
					t.Errorf("no off-page hazard at %s in %+v", id, res.Hazards)
					continue
				}
				if h.New != w.isNew {
					t.Errorf("%s: new %v, want %v", id, h.New, w.isNew)
				}
				suffixed := strings.Contains(h.Detail, "; copied from ")
				if w.source == "" && suffixed {
					t.Errorf("%s: detail %q names a source, want none", id, h.Detail)
				}
				if w.source != "" && !strings.HasSuffix(h.Detail, copiedSuffix(w.source)) {
					t.Errorf("%s: detail %q, want it to end %q", id, h.Detail, copiedSuffix(w.source))
				}
				if !strings.HasPrefix(h.Detail, "box [") || strings.Count(h.Detail, "; copied from ") > 1 {
					t.Errorf("%s: detail %q, want read's detail once suffixed at most", id, h.Detail)
				}
			}
		})
	}
}

// TestDuplicateReadHazardThenDelete: an off-page shape duplicated and
// the copy deleted leaves the drawing as it was: nothing written, no
// hazard (rulings R2, C15).
func TestDuplicateReadHazardThenDelete(t *testing.T) {
	path := offPageV1(t)
	before := readFile(t, path)
	res, err := Run(path, &ops.Plan{Ops: []ops.Spec{dup("page0/s1", "a"), &ops.ObjectDeleteSpec{At: "$a"}}}, Options{})
	if err != nil {
		t.Fatalf("duplicate then delete: %v", err)
	}
	if len(res.Hazards) != 0 || len(res.Parts) != 0 {
		t.Errorf("hazards %+v, parts %v: want none", res.Hazards, res.Parts)
	}
	if !bytes.Equal(readFile(t, path), before) {
		t.Error("duplicate then delete wrote the drawing")
	}
}
