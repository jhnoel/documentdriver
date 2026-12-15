package apply

import (
	"errors"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestDeletedShapeNotReused holds ruling C20 for vsdx objects: deleted
// lists an address only when it no longer resolves in the output. A
// shape deleted and then followed by an op that makes a shape cannot
// make the address resolve again: new shape IDs go above every ID the
// page held earlier in the plan (ruling D11), so the deleted shape's
// address stays deleted and the new shape takes another ID, whether the
// deleted one was the page's highest (s4) or not (s2). v3-styles page0
// holds s1 to s4.
func TestDeletedShapeNotReused(t *testing.T) {
	for _, row := range []struct {
		name, plan string
		deleted    []string
		made       string // the address the alias n names in the output
	}{
		{"highest deleted, object.add", `{"ops":[{"op":"object.delete","at":"page0/s4"},` +
			`{"op":"object.add","at":"page0","as":"n","geom":"rect","box":[10,10,50,50]}]}`, []string{"page0/s4"}, "page0/s5"},
		{"highest deleted, object.duplicate", `{"ops":[{"op":"object.delete","at":"page0/s4"},` +
			`{"op":"object.duplicate","at":"page0/s1","as":"n","dx":10,"dy":10}]}`, []string{"page0/s4"}, "page0/s5"},
		{"s2 deleted, object.add", `{"ops":[{"op":"object.delete","at":"page0/s2"},` +
			`{"op":"object.add","at":"page0","as":"n","geom":"rect","box":[10,10,50,50]}]}`, []string{"page0/s2"}, "page0/s5"},
		{"s2 deleted, object.duplicate", `{"ops":[{"op":"object.delete","at":"page0/s2"},` +
			`{"op":"object.duplicate","at":"page0/s1","as":"n","dx":10,"dy":10}]}`, []string{"page0/s2"}, "page0/s5"},
	} {
		t.Run(row.name, func(t *testing.T) {
			res, out, err := runPlan(t, vsdxtest.Fixture(t, "v3-styles"), row.plan)
			if err != nil {
				t.Fatal(err)
			}
			if !slices.Equal(res.Deleted, row.deleted) {
				t.Errorf("deleted %q, want %q", res.Deleted, row.deleted)
			}
			if got := res.Aliases["n"]; got != row.made {
				t.Errorf("the new shape is %s, want %s", got, row.made)
			}
			if !slices.Contains(changedIDs(t, res), row.made) {
				t.Errorf("changed %q lacks %s", changedIDs(t, res), row.made)
			}
			// The resolver agrees: a plan on the output cannot reach the
			// deleted address.
			for _, d := range row.deleted {
				_, _, err := runPlan(t, out, `{"ops":[{"op":"object.set","at":"`+d+`","box":[0,0,10,10]}]}`)
				if !notFound(err) {
					t.Errorf("%s resolves in the output (err %v), but deleted lists it", d, err)
				}
			}
		})
	}
}

// TestLayerAddressCase is C20's vsdx layer row: a layer address
// resolves only as spelled (the layers field matches a layer's name
// exactly), so page0/layer:connector does not reach v8-pages's
// Connector layer, and D3's case-only rename row (the old address in
// deleted) stands under C20's rule.
func TestLayerAddressCase(t *testing.T) {
	src := vsdxtest.Fixture(t, "v8-pages")
	_, _, err := runPlan(t, src, `{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[72,72,72,36],"layers":["page0/layer:connector"]}]}`)
	if !notFound(err) {
		t.Errorf("page0/layer:connector: err %v, want not_found", err)
	}
	if _, _, err := runPlan(t, src, `{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[72,72,72,36],"layers":["page0/layer:Connector"]}]}`); err != nil {
		t.Errorf("page0/layer:Connector: %v", err)
	}
	res, out, err := runPlan(t, src, `{"ops":[{"op":"page.set","at":"page0","layers":[{"index":0,"name":"Flowchart"},{"index":1,"name":"connector"}]}]}`)
	if err != nil {
		t.Fatal(err)
	}
	if want := []string{"page0/layer:Connector"}; !slices.Equal(res.Deleted, want) {
		t.Errorf("deleted %q, want %q", res.Deleted, want)
	}
	_, _, err = runPlan(t, out, `{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[72,72,72,36],"layers":["page0/layer:Connector"]}]}`)
	if !notFound(err) {
		t.Errorf("page0/layer:Connector after the case-only rename: err %v, want not_found", err)
	}
}

// notFound reports whether err is a not_found refusal.
func notFound(err error) bool {
	var one *cli.Error
	var many cli.Errors
	switch {
	case errors.As(err, &one):
		return one.Code == cli.CodeNotFound
	case errors.As(err, &many):
		return slices.ContainsFunc(many, func(e *cli.Error) bool { return e.Code == cli.CodeNotFound })
	}
	return false
}
