package apply

import (
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestPageSetLayersResult: page.set layers lists in changed the page
// and every object whose layers read shows differently (members of a
// deleted or renamed layer), and in deleted every layer address the
// input had that the output no longer has (a deleted layer, a renamed
// layer's old name), per contract §4 (hunt5 finding 3: changed was the
// page alone and deleted was empty). A reorder, which keeps every
// object on its layers by name, changes no object. The drawing is
// v8-pages with three objects added on page0: s2 on Flowchart, s3 on
// Connector, s4 on none; s1 is on both.
func TestPageSetLayersResult(t *testing.T) {
	src := filepath.Join(t.TempDir(), "layers.vsdx")
	setup, errs := ops.ParsePlan([]byte(`{"ops":[` +
		`{"op":"object.add","at":"page0","geom":"rect","box":[72,72,72,36],"layers":["page0/layer:Flowchart"]},` +
		`{"op":"object.add","at":"page0","geom":"rect","box":[72,144,72,36],"layers":["page0/layer:Connector"]},` +
		`{"op":"object.add","at":"page0","geom":"rect","box":[72,216,72,36]}]}`))
	if len(errs) > 0 {
		t.Fatal(errs)
	}
	if _, err := Run(vsdxtest.Fixture(t, "v8-pages"), setup, Options{Out: src}); err != nil {
		t.Fatal(err)
	}
	const f, c = `{"index":0,"name":"Flowchart"}`, `{"index":1,"name":"Connector"}`
	set := func(layers ...string) string {
		return `{"op":"page.set","at":"page0","layers":[` + strings.Join(layers, ",") + `]}`
	}
	for _, row := range []struct {
		name             string
		ops              []string
		changed, deleted []string
	}{
		{"delete the last", []string{set(f)}, []string{"page0", "page0/s1", "page0/s3"}, []string{"page0/layer:Connector"}},
		{"delete the first", []string{set(c)}, []string{"page0", "page0/s1", "page0/s2"}, []string{"page0/layer:Flowchart"}},
		{"delete all", []string{set()}, []string{"page0", "page0/s1", "page0/s2", "page0/s3"}, []string{"page0/layer:Flowchart", "page0/layer:Connector"}},
		{"rename", []string{set(`{"index":0,"name":"FlowX"}`, c)}, []string{"page0", "page0/s1", "page0/s2"}, []string{"page0/layer:Flowchart"}},
		{"rename and delete", []string{set(`{"index":1,"name":"Wires"}`)}, []string{"page0", "page0/s1", "page0/s2", "page0/s3"}, []string{"page0/layer:Flowchart", "page0/layer:Connector"}},
		{"reorder", []string{set(c, f)}, []string{"page0"}, nil},
		{"hide", []string{set(`{"index":0,"visible":false}`, c)}, []string{"page0"}, nil},
		{"add", []string{set(f, c, `{"name":"New"}`)}, []string{"page0"}, nil},
		{"delete then add the name again", []string{set(f), set(f, `{"name":"Connector"}`)}, []string{"page0", "page0/s1", "page0/s3"}, nil},
		{"add then delete", []string{set(f, c, `{"name":"New"}`), set(f, c)}, nil, nil},
		{"add, delete and hide", []string{set(f, c, `{"name":"New"}`), set(`{"index":0,"visible":false}`, c)}, []string{"page0"}, nil},
		{"delete and add the name in one op", []string{set(f, `{"name":"Connector"}`)}, []string{"page0", "page0/s1", "page0/s3"}, nil},
		{"rename and back", []string{set(`{"index":0,"name":"FlowX"}`, c), set(f, c)}, nil, nil},
		{"rename then delete", []string{set(`{"index":0,"name":"FlowX"}`, c), set(c)}, []string{"page0", "page0/s1", "page0/s2"}, []string{"page0/layer:Flowchart"}},
	} {
		t.Run(row.name, func(t *testing.T) {
			p, errs := ops.ParsePlan([]byte(`{"ops":[` + strings.Join(row.ops, ",") + `]}`))
			if len(errs) > 0 {
				t.Fatal(errs)
			}
			res, err := Run(src, p, Options{DryRun: true, ChangedIDs: true})
			if err != nil {
				t.Fatal(err)
			}
			var changed []string
			for _, raw := range res.Changed {
				changed = append(changed, strings.Trim(string(raw), `"`))
			}
			slices.Sort(changed)
			if !slices.Equal(changed, row.changed) {
				t.Errorf("changed = %q, want %q", changed, row.changed)
			}
			deleted := slices.Clone(res.Deleted)
			want := slices.Clone(row.deleted)
			slices.Sort(deleted)
			slices.Sort(want)
			if !slices.Equal(deleted, want) {
				t.Errorf("deleted = %q, want %q", res.Deleted, row.deleted)
			}
		})
	}
}
