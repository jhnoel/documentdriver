package ops_test

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestLayerAddressBadCharacter checks the rows of ruling D4: a layer
// address holding a character XML cannot store names no layer of any
// document, so object.set and object.add refuse it with the plan,
// before the drawing opens, as invalid_operation at the item, reported
// together with another op's plan fault; an address that is not a
// layer address is refused with the plan too; a well-formed name no
// page holds is still not_found when the op runs.
func TestLayerAddressBadCharacter(t *testing.T) {
	for _, tc := range []struct {
		plan  string
		paths []string
	}{
		{`{"ops":[{"op":"object.set","at":"page0/s1","layers":["page0/layer:A\u0001"]},{"op":"object.set","at":"page0/s1"}]}`, []string{"ops[0].layers[0]", "ops[1]"}},
		{`{"ops":[{"op":"object.set","at":"page0/s1","layers":["page0/layer:Flowchart","$a/layer:B￿"]}]}`, []string{"ops[0].layers[1]"}},
		{`{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[0,0,72,72],"layers":["page0/layer:A\u0001"]}]}`, []string{"ops[0].layers[0]"}},
		{`{"ops":[{"op":"object.set","at":"page0/s1","layers":["page0/s3"]}]}`, []string{"ops[0].layers[0]"}},
	} {
		_, errs := ops.ParsePlan([]byte(tc.plan))
		if len(errs) != len(tc.paths) {
			t.Errorf("%s: %d faults %v, want %d at %v", tc.plan, len(errs), errs, len(tc.paths), tc.paths)
			continue
		}
		for i, e := range errs {
			if e.Path != tc.paths[i] {
				t.Errorf("%s: fault %d at %q, want %q", tc.plan, i, e.Path, tc.paths[i])
			}
			if i == 0 && e.Code != cli.CodeInvalidOperation {
				t.Errorf("%s: fault %d is %s, want invalid_operation", tc.plan, i, e.Code)
			}
		}
	}
	src := vsdxtest.Fixture(t, "v8-pages")
	expectRefusalCode(t, src, `{"ops":[{"op":"object.set","at":"page0/s1","layers":["page0/layer:Nope"]}]}`, cli.CodeNotFound, "layers[0]")
}
