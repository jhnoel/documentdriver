package apply

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestPropSetFormulaIdentity checks prop.set on a row whose Value is
// bound to a formula vsdx does not evaluate (V1 s1 with Status
// INDEX(0,Prop.Status.Format), as 88 corpus rows store): the value
// read shows sent back writes nothing (contract §3: a value equal to
// what read shows writes nothing; it was refused), and another value
// is still refused operation_failed at value.
func TestPropSetFormulaIdentity(t *testing.T) {
	src := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {"<Section N='Character'>",
			"<Section N='Property'><Row N='Status'><Cell N='Value' V='Open' F='INDEX(0,Prop.Status.Format)'/><Cell N='Label' V='Status'/><Cell N='Type' V='0'/></Row></Section><Section N='Character'>"},
	})
	p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"prop.set","at":"page0/s1/prop:Status","value":"Open"}]}`))
	if len(errs) != 0 {
		t.Fatal(errs)
	}
	res, err := Run(src, p, Options{DryRun: true})
	if err != nil {
		t.Fatalf("identity: %v", err)
	}
	if len(res.Parts) != 0 || len(res.Changed) != 0 {
		t.Errorf("identity: parts %v changed %s, want a no-op", res.Parts, res.Changed)
	}
	p, errs = ops.ParsePlan([]byte(`{"ops":[{"op":"prop.set","at":"page0/s1/prop:Status","value":"Closed"}]}`))
	if len(errs) != 0 {
		t.Fatal(errs)
	}
	_, err = Run(src, p, Options{DryRun: true})
	ce, ok := errors.AsType[*cli.Error](err)
	if !ok || ce.Code != cli.CodeOperationFailed || ce.Path != "ops[0].value" {
		t.Errorf("another value: %v, want operation_failed at ops[0].value", err)
	}
}
