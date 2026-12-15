package apply

import (
	"bytes"
	"errors"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// The tests here hold ruling C17 for vsdx object.duplicate: a copy
// carries what its source holds, defects of the input included. Each
// integrity finding copied into the copy is a hazard on the copy, new
// true (ruling C21: the output has an occurrence the input did not),
// its detail naming the source; the copy never holds a kind of
// finding, or more of one, than its source held in the input.

// styleDefectGroup is fixture V4 with child page0/s11 of group
// page0/s10 naming LineStyle 77, which no style sheet has: one
// unresolved-style finding at page0/s11 in the input.
func styleDefectGroup(t *testing.T) string {
	t.Helper()
	return vsdxtest.Patched(t, "v4-groups", map[string][2]string{
		"visio/pages/page1.xml": {"<Shape ID='11' Type='Shape' LineStyle='3'", "<Shape ID='11' Type='Shape' LineStyle='77'"},
	})
}

// dup is an object.duplicate of at, named as when as is not "".
func dup(at, as string) *ops.ObjectDuplicateSpec {
	return &ops.ObjectDuplicateSpec{At: at, As: as}
}

// copiedHazards returns the hazards of res of kind.
func copiedHazards(res *plan.Result, kind string) []plan.Hazard {
	var out []plan.Hazard
	for _, h := range res.Hazards {
		if h.Kind == kind {
			out = append(out, h)
		}
	}
	return out
}

// TestDuplicateCarriesInputDefects: a copy of a shape holding an
// integrity finding the input already had applies (contract §10), and
// each copied finding is a hazard on the copy's output address, new
// true (ruling C21), its detail naming the input shape it was copied from. A copy
// of the copy is budgeted by the input shape too.
func TestDuplicateCarriesInputDefects(t *testing.T) {
	for _, tc := range []struct {
		name  string
		path  func(*testing.T) string
		specs []ops.Spec
		kind  string
		// want maps each hazard id to the source its detail names.
		want map[string]string
	}{
		{"master instance of a missing master", func(t *testing.T) string { return vsdxtest.Fixture(t, "v10-defects") },
			[]ops.Spec{dup("page0/s8", "")}, "unresolved-master", map[string]string{"page0/s11": "page0/s8"}},
		{"a group whose child names a missing style", styleDefectGroup,
			[]ops.Spec{dup("page0/s10", "")}, "unresolved-style", map[string]string{"page0/s23": "page0/s11"}},
		{"a copy of the copy", func(t *testing.T) string { return vsdxtest.Fixture(t, "v10-defects") },
			[]ops.Spec{dup("page0/s8", "a"), dup("$a", "")}, "unresolved-master", map[string]string{"page0/s11": "page0/s8", "page0/s12": "page0/s8"}},
		{"the source deleted after it was copied", func(t *testing.T) string { return vsdxtest.Fixture(t, "v10-defects") },
			[]ops.Spec{dup("page0/s8", ""), &ops.ObjectDeleteSpec{At: "page0/s8"}}, "unresolved-master", map[string]string{"page0/s11": "page0/s8"}},
		{"the copy's child copied again", styleDefectGroup,
			[]ops.Spec{dup("page0/s10", ""), dup("page0/s23", "")}, "unresolved-style", map[string]string{"page0/s23": "page0/s11", "page0/s26": "page0/s11"}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			path := tc.path(t)
			out := filepath.Join(t.TempDir(), "out.vsdx")
			res, err := Run(path, &ops.Plan{Ops: tc.specs}, Options{Out: out})
			if err != nil {
				t.Fatalf("duplicate of a shape with the input's own defect: %v", err)
			}
			got := copiedHazards(res, tc.kind)
			if len(got) != len(tc.want) {
				t.Fatalf("hazards %+v, want one %s on each of %v", res.Hazards, tc.kind, tc.want)
			}
			for _, h := range got {
				src, ok := tc.want[h.ID]
				if !ok || !h.New || !strings.HasSuffix(h.Detail, "; copied from "+src+", which has it in the input") {
					t.Errorf("hazard %+v: want id in %v, new true, detail ending with the source %s", h, tc.want, src)
				}
			}
		})
	}
}

// TestDuplicateThenDeleteWritesNothing: a duplicate of a shape with an
// input defect whose copy a later operation deletes leaves the drawing
// as it was: nothing written, no hazard (rulings R2, C15).
func TestDuplicateThenDeleteWritesNothing(t *testing.T) {
	path := vsdxtest.Fixture(t, "v10-defects")
	before := readFile(t, path)
	res, err := Run(path, &ops.Plan{Ops: []ops.Spec{dup("page0/s8", "a"), &ops.ObjectDeleteSpec{At: "$a"}}}, Options{})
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

// defectOp is a test-only operation: it duplicates At and then sets
// attribute Attr of the copy (the top-level copied shape) to Value
// through the edit core, so that the copy holds a finding its source
// did not have in the input.
type defectOp struct {
	At, Attr, Value string
}

// Run duplicates o.At and sets o.Attr on the copy.
func (o *defectOp) Run(ws *edit.Workspace, aliases map[string]string, units string, src ids.Source) (string, []string, []string, string, error) {
	d := &ops.ObjectDuplicateSpec{At: o.At}
	as, changed, deleted, stale, err := d.Run(ws, aliases, units, src)
	if err != nil {
		return "", nil, nil, "", err
	}
	part := ws.Doc().Pages[0].Part
	created, err := ws.Core().CreatedIn(part)
	if err != nil || len(created) == 0 {
		return "", nil, nil, "", errors.Join(errors.New("no created copy"), err)
	}
	if err := ws.Core().SetCreatedAttr(created[0], o.Attr, o.Value); err != nil {
		return "", nil, nil, "", err
	}
	return as, changed, deleted, stale, nil
}

// TestDuplicateRefusesMoreThanItsSource: a copy that holds a second
// finding of the kind its source held once, or a kind its source did
// not hold, is still refused at save as invalid_output, and nothing is
// written.
func TestDuplicateRefusesMoreThanItsSource(t *testing.T) {
	for _, tc := range []struct {
		name, attr, value, kind string
	}{
		{"a second unresolved style", "FillStyle", "78", "unresolved-style"},
		{"an unresolved master the source lacks", "Master", "99", "unresolved-master"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			path := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
				"visio/pages/page1.xml": {"LineStyle='3'", "LineStyle='77'"},
			})
			before := readFile(t, path)
			_, err := Run(path, &ops.Plan{Ops: []ops.Spec{&defectOp{At: "page0/s1", Attr: tc.attr, Value: tc.value}}}, Options{})
			var ce *cli.Error
			if !errors.As(err, &ce) || ce.Code != cli.CodeInvalidOutput || ce.Path != "ops[0]" || !strings.Contains(ce.Detail, tc.kind) {
				t.Fatalf("got %v, want invalid_output at ops[0] with %s", err, tc.kind)
			}
			if !bytes.Equal(readFile(t, path), before) {
				t.Error("a refused plan wrote the drawing")
			}
		})
	}
}

// TestDuplicateUnreadableStaysAtTheOp: a shape the operation cannot
// parse is refused at the operation with unreadable_target (§10), not
// carried, not refused at save and not internal: a shape on a page that
// is not well-formed, and a group holding a shape whose ID is not a
// number (the copy cannot be numbered). Nothing is written.
func TestDuplicateUnreadableStaysAtTheOp(t *testing.T) {
	for _, tc := range []struct {
		name, at string
		path     func(*testing.T) string
	}{
		{"a shape on an unreadable page", "page2/s1", func(t *testing.T) string { return vsdxtest.Fixture(t, "v10-defects") }},
		{"a group holding a shape with no readable ID", "page0/s10", func(t *testing.T) string {
			return vsdxtest.Patched(t, "v4-groups", map[string][2]string{
				"visio/pages/page1.xml": {"<Shape ID='11' Type='Shape'", "<Shape ID='x' Type='Shape'"},
			})
		}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			path := tc.path(t)
			before := readFile(t, path)
			_, err := Run(path, &ops.Plan{Ops: []ops.Spec{dup(tc.at, "")}}, Options{})
			var ce *cli.Error
			if !errors.As(err, &ce) || ce.Code != cli.CodeUnreadableTarget || !strings.HasPrefix(ce.Path, "ops[0]") {
				t.Fatalf("got %v, want unreadable_target at ops[0]", err)
			}
			if !bytes.Equal(readFile(t, path), before) {
				t.Error("a refused plan wrote the drawing")
			}
		})
	}
}
