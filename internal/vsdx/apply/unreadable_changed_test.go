package apply

import (
	"encoding/json"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestChangedUnreadableUnit checks that a changed unit read leaves out
// (page0/s2 of v5-glue with PinX 1E+307, whose box overflows in points)
// is still listed in changed, as {"id"} alone with --changed full and
// as its address with --changed ids, and that a readable neighbour
// edited in the same plan is read back as read shows it (hunt
// finding 5: the failed read-back was swallowed and changed was []).
func TestChangedUnreadableUnit(t *testing.T) {
	src := vsdxtest.Patched(t, "v5-glue", map[string][2]string{
		"visio/pages/page1.xml": {"N='PinX' V='5'", "N='PinX' V='1E+307'"},
	})
	p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"object.set","at":"page0/s2","name":"Far"},{"op":"object.set","at":"page0/s1","name":"Near"}]}`))
	if len(errs) > 0 {
		t.Fatal(errs)
	}
	res, err := Run(src, p, Options{DryRun: true})
	if err != nil {
		t.Fatal(err)
	}
	if len(res.Changed) != 2 {
		t.Fatalf("changed = %s, want page0/s2 and page0/s1", res.Changed)
	}
	if got := string(res.Changed[0]); got != `{"id":"page0/s2"}` {
		t.Errorf("changed[0] = %s, want {\"id\":\"page0/s2\"}", got)
	}
	var near struct {
		ID   string `json:"id"`
		Name string `json:"name"`
	}
	if err := json.Unmarshal(res.Changed[1], &near); err != nil {
		t.Fatal(err)
	}
	if near.ID != "page0/s1" || near.Name != "Near" {
		t.Errorf("changed[1] = %s, want page0/s1 named Near", res.Changed[1])
	}
	res, err = Run(src, p, Options{DryRun: true, ChangedIDs: true})
	if err != nil {
		t.Fatal(err)
	}
	if len(res.Changed) != 2 || string(res.Changed[0]) != `"page0/s2"` || string(res.Changed[1]) != `"page0/s1"` {
		t.Errorf("changed ids = %s, want [page0/s2 page0/s1]", res.Changed)
	}
}
