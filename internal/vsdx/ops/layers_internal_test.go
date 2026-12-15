package ops

import (
	"reflect"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestDecodeLayers checks the layer decoders: read's form decodes
// into the specs (id kept, members given set, others nil), [] is an
// empty list, and each fault is reported at its member's path with
// its code, all together.
func TestDecodeLayers(t *testing.T) {
	p, errs := ParsePlan([]byte(`{"ops":[
		{"op":"page.set","at":"page0","layers":[{"id":"page0/layer:A","name":"A","index":0,"visible":true,"print":false,"lock":true},{"name":"New"}]},
		{"op":"page.set","at":"page0","layers":[]},
		{"op":"object.set","at":"page0/s1","layers":["page0/layer:A","$p/layer:Two words"]},
		{"op":"object.add","at":"page0","geom":"rect","box":[0,0,72,72],"layers":[]}]}`))
	if len(errs) != 0 {
		t.Fatalf("ParsePlan: %v", errs)
	}
	zero, yes, no, a, n := 0, true, false, "A", "New"
	want := []LayerSpec{
		{ID: "page0/layer:A", Index: &zero, Name: &a, Visible: &yes, Print: &no, Lock: &yes},
		{Name: &n},
	}
	if got := *p.Ops[0].(*PageSetSpec).Layers; !reflect.DeepEqual(got, want) {
		t.Errorf("layers = %+v, want %+v", got, want)
	}
	if l := p.Ops[1].(*PageSetSpec).Layers; l == nil || len(*l) != 0 {
		t.Errorf("layers [] = %v, want an empty list", l)
	}
	if got := *p.Ops[2].(*ObjectSetSpec).Layers; !reflect.DeepEqual(got, []string{"page0/layer:A", "$p/layer:Two words"}) {
		t.Errorf("object layers = %v", got)
	}
	if l := p.Ops[3].(*ObjectAddSpec).Layers; l == nil || len(*l) != 0 {
		t.Errorf("object.add layers [] = %v, want an empty list", l)
	}

	_, errs = ParsePlan([]byte(`{"ops":[
		{"op":"page.set","at":"page0","layers":[{"index":0},{"index":0},{"index":-1},{"name":""},{"name":"a\u0007"},{"visible":true},{"bogus":1,"name":"x"},{"lock":"yes","name":"y"},"L"]},
		{"op":"page.set","at":"page0","layers":{"name":"x"}},
		{"op":"object.set","at":"page0/s1","layers":["page0/s1","page0/layer:A","page0/layer:A",3,"$p/layer:","master2/layer:A"]},
		{"op":"object.add","at":"page0","geom":"rect","box":[0,0,72,72],"layers":"page0/layer:A"}]}`))
	type fault struct{ code, path string }
	var got []fault
	for _, e := range errs {
		got = append(got, fault{e.Code, e.Path})
	}
	wantFaults := []fault{
		{cli.CodeInvalidOperation, "ops[0].layers[1].index"},
		{cli.CodeInvalidOperation, "ops[0].layers[2].index"},
		{cli.CodeInvalidOperation, "ops[0].layers[3].name"},
		{cli.CodeInvalidOperation, "ops[0].layers[4].name"},
		{cli.CodeInvalidOperation, "ops[0].layers[5]"},
		{cli.CodeInvalidPlan, "ops[0].layers[6].bogus"},
		{cli.CodeInvalidPlan, "ops[0].layers[7].lock"},
		{cli.CodeInvalidPlan, "ops[0].layers[8]"},
		{cli.CodeInvalidPlan, "ops[1].layers"},
		{cli.CodeInvalidOperation, "ops[2].layers[0]"},
		{cli.CodeInvalidOperation, "ops[2].layers[2]"},
		{cli.CodeInvalidPlan, "ops[2].layers[3]"},
		{cli.CodeInvalidOperation, "ops[2].layers[4]"},
		{cli.CodeInvalidOperation, "ops[2].layers[5]"},
		{cli.CodeInvalidPlan, "ops[3].layers"},
	}
	if !reflect.DeepEqual(got, wantFaults) {
		t.Errorf("faults =\n%v\nwant\n%v", got, wantFaults)
	}
}

// TestLayersAloneIsAField checks that layers alone is a field to set
// on object.set and page.set: each passes the rules with only at and
// layers.
func TestLayersAloneIsAField(t *testing.T) {
	if _, errs := ParsePlan([]byte(`{"ops":[{"op":"object.set","at":"page0/s1","layers":[]},{"op":"page.set","at":"page0","layers":[]}]}`)); len(errs) != 0 {
		t.Errorf("ParsePlan: %v", errs)
	}
}

// TestDecodeLayerColor checks page.set layers' color: "none", a bare
// "#rrggbb" (stored upper case) and {"hex", "transparency"} decode;
// each fault is at its member's path with its code, together: a hex
// that is not #RRGGBB, another string and a transparency outside 0 to
// 100 are invalid_operation; a missing hex, an unknown member and
// another JSON kind are invalid_plan.
func TestDecodeLayerColor(t *testing.T) {
	p, errs := ParsePlan([]byte(`{"ops":[{"op":"page.set","at":"page0","layers":[
		{"index":0,"color":"none"},{"index":1,"color":"#ff0000"},{"name":"N","color":{"hex":"#00FF00","transparency":12.5}}]}]}`))
	if len(errs) != 0 {
		t.Fatalf("ParsePlan: %v", errs)
	}
	got := *p.Ops[0].(*PageSetSpec).Layers
	want := []*LayerColorSpec{{None: true}, {Hex: "#FF0000"}, {Hex: "#00FF00", Transparency: 12.5}}
	for i, w := range want {
		if !reflect.DeepEqual(got[i].Color, w) {
			t.Errorf("layers[%d].color = %+v, want %+v", i, got[i].Color, w)
		}
	}
	_, errs = ParsePlan([]byte(`{"ops":[{"op":"page.set","at":"page0","layers":[
		{"index":0,"color":"#GG0000"},{"index":1,"color":"red"},{"index":2,"color":{"hex":"#000000","transparency":101}},
		{"index":3,"color":{"transparency":5}},{"index":4,"color":{"hex":"#000000","alpha":1}},{"index":5,"color":5},
		{"index":6,"color":{"hex":"#000000","transparency":-1}},{"index":7,"color":{"hex":"#00000"}}]}]}`))
	type fault struct{ code, path string }
	var faults []fault
	for _, e := range errs {
		faults = append(faults, fault{e.Code, e.Path})
	}
	wantFaults := []fault{
		{cli.CodeInvalidOperation, "ops[0].layers[0].color"},
		{cli.CodeInvalidOperation, "ops[0].layers[1].color"},
		{cli.CodeInvalidOperation, "ops[0].layers[2].color.transparency"},
		{cli.CodeInvalidPlan, "ops[0].layers[3].color.hex"},
		{cli.CodeInvalidPlan, "ops[0].layers[4].color.alpha"},
		{cli.CodeInvalidPlan, "ops[0].layers[5].color"},
		{cli.CodeInvalidOperation, "ops[0].layers[6].color.transparency"},
		{cli.CodeInvalidOperation, "ops[0].layers[7].color.hex"},
	}
	if !reflect.DeepEqual(faults, wantFaults) {
		t.Errorf("faults =\n%v\nwant\n%v", faults, wantFaults)
	}
}
