package ops

import (
	"strings"
	"testing"
)

// TestRedlineField: redline is auto or exact, on the plan and on an
// operation that replaces text, in both modes; another operation does not
// take it; and it moves no id (SeedJSON).
func TestRedlineField(t *testing.T) {
	text := func(mode, plan, op string) []byte {
		return []byte(`{"author":"Ann","change_mode":"` + mode + `"` + plan + `,"ops":[{"op":"text.replace","at":"0000000A","select":"x","with":"redline"` + op + `}]}`)
	}
	auto, errs := ParsePlan(text("track", "", ""))
	if len(errs) > 0 {
		t.Fatal(errs)
	}
	if auto.SeedJSON() != auto.CanonicalJSON() {
		t.Errorf("the seed of a plan without redline: %s, want %s", auto.SeedJSON(), auto.CanonicalJSON())
	}
	for _, mode := range []string{"track", "direct"} {
		for value, ok := range map[string]bool{`"auto"`: true, `"exact"`: true, `"Exact"`: false, `true`: false, `null`: false} {
			field := `,"redline":` + value
			for path, plan := range map[string][]byte{"redline": text(mode, field, ""), "ops[0].redline": text(mode, "", field)} {
				p, errs := ParsePlan(plan)
				switch {
				case !ok && (len(errs) != 1 || errs[0].Code != "invalid_plan" || errs[0].Path != path):
					t.Errorf("%s: %v, want invalid_plan at %s", plan, errs, path)
				case ok && len(errs) > 0:
					t.Errorf("%s: %v", plan, errs)
				case ok && !strings.Contains(p.CanonicalJSON(), field[1:]):
					t.Errorf("%s: canonical JSON %s", plan, p.CanonicalJSON())
				case ok && mode == "track" && p.SeedJSON() != auto.CanonicalJSON():
					t.Errorf("%s: seed %s, want %s", plan, p.SeedJSON(), auto.CanonicalJSON())
				}
			}
		}
	}
	_, errs = ParsePlan([]byte(`{"author":"Ann","change_mode":"track","ops":[{"op":"text.insert","at":"0000000A","position":"after","with":"x","redline":"exact"}]}`))
	if len(errs) != 1 || errs[0].Path != "ops[0].redline" {
		t.Errorf("text.insert takes redline: %v", errs)
	}
}
