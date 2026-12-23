package apply

import (
	"encoding/json"
	"fmt"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// nestedChains is the count of top-level groups of the nested drawing.
const nestedChains = 20

// TestScalingPageSet checks that page.set costs time and memory linear in
// the shapes it changes: a new page size on many shapes and glued
// connectors, on many shapes of one ID, and a layer deleted from groups
// that nest deeper the more there are.
func TestScalingPageSet(t *testing.T) {
	for _, c := range []struct {
		name, plan string
		drawing    func(n int) string
	}{
		{"glued shapes", `{"ops":[{"op":"page.set","at":"page0","orientation":"landscape"}]}`,
			func(n int) string { return vsdxtest.Generated(t, n) }},
		{"one ID", `{"ops":[{"op":"page.set","at":"page0","orientation":"landscape"}]}`,
			func(n int) string { return vsdxtest.GeneratedShared(t, n) }},
		{"nested groups", `{"ops":[{"op":"page.set","at":"page0","layers":[]}]}`,
			func(n int) string { return vsdxtest.GeneratedNested(t, n, nestedChains) }},
	} {
		setup := func(n int) (func() error, error) {
			p, errs := ops.ParsePlan([]byte(c.plan))
			if len(errs) > 0 {
				return nil, errs
			}
			path := c.drawing(n)
			return func() error {
				_, err := Run(path, p, Options{Out: filepath.Join(t.TempDir(), "out.vsdx")})
				return err
			}, nil
		}
		laws.Scales(t, "vsdx page.set "+c.name, setup)
		laws.TimeScales(t, "vsdx page.set "+c.name, setup)
	}
}

// TestScalingWithDescendants checks that finding what a plan changed
// inside groups takes time linear in the objects of the page when every
// one of them is listed as changed.
func TestScalingWithDescendants(t *testing.T) {
	setup := func(n int) (func() error, error) {
		page := &pageParts{objects: map[string]json.RawMessage{}, parent: map[string]string{}}
		var changed []string
		for i := range 4 * n {
			id := vsd.ShapeID("page0", uint32(i+1), 1)
			changed = append(changed, id)
			page.order = append(page.order, id)
			page.objects[id] = json.RawMessage(id)
		}
		pages := map[string]*pageParts{"page0": page}
		return func() error {
			if got := withDescendants(changed, pages, pages); !slices.Equal(got, changed) {
				return fmt.Errorf("%d objects, want %d", len(got), len(changed))
			}
			return nil
		}, nil
	}
	laws.Scales(t, "vsdx changed descendants", setup)
	laws.TimeScales(t, "vsdx changed descendants", setup)
}

// TestScalingPageRename checks that a plan of many renames costs time and
// memory linear in the renames and the drawing, when each rewrites a
// reference on a page of many shapes.
func TestScalingPageRename(t *testing.T) {
	setup := func(n int) (func() error, error) {
		var shapes strings.Builder
		for i := range n {
			fmt.Fprintf(&shapes, "<Shape ID='%d' Type='Shape'><Cell N='PinX' V='2'/><Cell N='PinY' V='3' F='Sheet.1!PinY'/></Shape>", i+10)
		}
		path := vsdxtest.Patched(t, "v20-refs", map[string][2]string{
			"visio/pages/page3.xml": {"</Shapes>", shapes.String() + "</Shapes>"},
		})
		plan := &ops.Plan{}
		for i := range n {
			plan.Ops = append(plan.Ops, &ops.PageRenameSpec{At: "page1", Name: fmt.Sprintf("Name %d", i)})
		}
		return func() error {
			_, err := Run(path, plan, Options{Out: filepath.Join(t.TempDir(), "out.vsdx")})
			return err
		}, nil
	}
	laws.Scales(t, "vsdx page.rename", setup)
	laws.TimeScales(t, "vsdx page.rename", setup)
}

// TestScalingManyPages checks that a plan that changes a shape on each of
// many pages costs time and memory linear in the pages.
func TestScalingManyPages(t *testing.T) {
	setup := func(n int) (func() error, error) {
		pages := n / 4
		path := vsdxtest.GeneratedPages(t, pages, 4)
		plan := &ops.Plan{}
		for i := range pages {
			plan.Ops = append(plan.Ops, &ops.TextSetSpec{At: vsd.ShapeID(vsd.PageID(uint32(i), 1), 1, 1), HTML: "new"})
		}
		return func() error {
			_, err := Run(path, plan, Options{Out: filepath.Join(t.TempDir(), "out.vsdx")})
			return err
		}, nil
	}
	laws.Scales(t, "vsdx many pages", setup)
	laws.TimeScales(t, "vsdx many pages", setup)
}
