package apply

import (
	"errors"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// delMarker is the element Visio writes inside a master instance for
// a master sub-shape the instance deleted (MS-VSDX's Shape Del, "deleted
// locally"), with the ID Visio gives it: the unsigned maximum, as in
// the corpus's 60973.vsdx.
const delMarker = "<Shape Del='1' MasterShape='6' ID='4294967295'/>"

// deletedDrawing returns V2 with the Pair instance's Left sub-shape
// (page0/s4) replaced by Visio's deletion marker: live shape IDs 1, 2,
// 3 and 5, and the marker.
func deletedDrawing(t *testing.T) string {
	t.Helper()
	return vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/pages/page1.xml": {"<Shape ID='4' Type='Shape' MasterShape='6'/>", delMarker},
	})
}

// applyDeleted runs planText on path and returns the output page XML,
// or the error.
func applyDeleted(t *testing.T, path, planText string) (string, error) {
	t.Helper()
	parsed, errs := ops.ParsePlan([]byte(planText))
	if len(errs) != 0 || parsed == nil {
		t.Fatalf("plan %s: parse errors %v", planText, errs)
	}
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if _, err := Run(path, parsed, Options{Out: out}); err != nil {
		return "", err
	}
	return string(partBytes(t, out, "visio/pages/page1.xml")), nil
}

// TestDeletedSubShapeOps checks hunt3 finding 1 on the write side. A
// Del="1" marker's ID (4294967295) is not counted when choosing a new
// ID: object.add, object.duplicate and group.create succeed with IDs
// after the largest live one (5), and the marker stays byte for byte
// (a duplicated instance's copy keeps its own marker unchanged). The
// marker is not an object: text.set at its address is not_found, and
// text.replace does not find its master's text.
func TestDeletedSubShapeOps(t *testing.T) {
	path := deletedDrawing(t)
	for _, tc := range []struct {
		name, plan string
		wantID     string // a new shape's ID attribute
		markers    int
	}{
		{"add", `{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50]}]}`, "ID='6'", 1},
		{"duplicate instance", `{"ops":[{"op":"object.duplicate","at":"page0/s3"}]}`, "ID='7'", 2},
		{"group", `{"ops":[{"op":"group.create","at":["page0/s1","page0/s2"]}]}`, "ID='6'", 1},
	} {
		t.Run(tc.name, func(t *testing.T) {
			page, err := applyDeleted(t, path, tc.plan)
			if err != nil {
				t.Fatalf("apply: %v", err)
			}
			if !strings.Contains(page, tc.wantID) {
				t.Errorf("output page has no new shape with %s", tc.wantID)
			}
			if got := strings.Count(page, delMarker); got != tc.markers {
				t.Errorf("output page has %d deletion markers byte for byte, want %d", got, tc.markers)
			}
		})
	}
	t.Run("text.set", func(t *testing.T) {
		_, err := applyDeleted(t, path, `{"ops":[{"op":"text.set","at":"page0/s4294967295","html":"x"}]}`)
		var ce *cli.Error
		if !errors.As(err, &ce) || ce.Code != cli.CodeNotFound || ce.Path != "ops[0].at" {
			t.Errorf("text.set on the marker: %v, want not_found at ops[0].at", err)
		}
	})
	t.Run("text.replace", func(t *testing.T) {
		_, err := applyDeleted(t, path, `{"ops":[{"op":"text.replace","at":"page0","select":"Left","with":"Gone"}]}`)
		var ce *cli.Error
		if !errors.As(err, &ce) || ce.Code != cli.CodeNotFound || ce.Path != "ops[0].select" {
			t.Errorf("text.replace of the marker's master text: %v, want not_found at ops[0].select", err)
		}
	})
}

// TestShapeIDSpaceExhausted checks that a page whose live shape holds
// the largest shape ID refuses a new shape as operation_failed at
// ops[0], never internal, with the message naming the page, its highest
// ID and the shape that holds it (ruling D11; C-batch3-4 supersedes the
// earlier ops[0].at path: nothing in at is wrong, and group.create's at
// names no page). The duplicate of page0/s1, one shape, needs one ID;
// and with 4294967295 held there are none above it whatever the count,
// so edit.ShapeIDsExhausted.Reason gives the "no shape ID above" form
// for all three (the "no N shape IDs above" form is only for a highest
// ID below the largest, as id_exhausted_test.go's group row shows).
func TestShapeIDSpaceExhausted(t *testing.T) {
	path := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/pages/page1.xml": {"<Shape ID='5' Type='Shape' MasterShape='7'>", "<Shape ID='4294967295' Type='Shape' MasterShape='7'>"},
	})
	for _, planText := range []string{
		`{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50]}]}`,
		`{"ops":[{"op":"object.duplicate","at":"page0/s1"}]}`,
		`{"ops":[{"op":"group.create","at":["page0/s1","page0/s2"]}]}`,
	} {
		_, err := applyDeleted(t, path, planText)
		var ce *cli.Error
		const want = "page0 has no shape ID above 4294967295 (held by page0/s4294967295)"
		if !errors.As(err, &ce) || ce.Code != cli.CodeOperationFailed || ce.Path != "ops[0]" || ce.Message != want {
			t.Errorf("%s: %v, want operation_failed at ops[0]: %q", planText, err, want)
		}
	}
}
