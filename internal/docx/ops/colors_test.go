package ops

import (
	"strings"
	"testing"
)

// TestColors: a colour in lower case or without its # is the plan with
// #RRGGBB (a marker_color with a # the one without), and anything else is
// refused with the form.
func TestColors(t *testing.T) {
	for _, c := range []struct{ op, standard, message string }{
		{`{"op":"text.format","at":"0000000A","select":"x","color":"COLOR"}`, "#7F7FA0", "color must be #RRGGBB"},
		{`{"op":"table.format","at":"table:1","format":{"borders":{"inside_vertical":{"style":"single","color":"COLOR"}}}}`, "#7F7FA0", "border color must be #RRGGBB"},
		{`{"op":"cell.format","at":"table:1/row:1/cell:1","format":{"borders":{"top":{"style":"single","color":"COLOR"}}}}`, "#7F7FA0", "border color must be #RRGGBB"},
		{`{"op":"cell.format","at":"table:1/row:1/cell:1","format":{"fill":"COLOR"}}`, "#7F7FA0", "cell fill must be #RRGGBB"},
		{`{"op":"list.set","at":["0000000A"],"levels":[{"format":"decimal","label":"%1.","marker_color":"COLOR"}]}`, "7F7FA0", "six-digit RGB color"},
	} {
		plan := func(color string) []byte {
			return []byte(`{"author":"Ann","change_mode":"track","ops":[` + strings.Replace(c.op, "COLOR", color, 1) + `]}`)
		}
		want, errs := ParsePlan(plan(c.standard))
		if len(errs) > 0 {
			t.Fatal(errs)
		}
		forms := []string{"#7F7FA0", "7F7FA0"}
		if c.standard[0] == '#' {
			forms = append(forms, "#7f7fa0", "7f7fA0")
		}
		for _, form := range forms {
			if got, errs := ParsePlan(plan(form)); len(errs) > 0 || got.CanonicalJSON() != want.CanonicalJSON() {
				t.Errorf("%s %s: %v", c.op, form, errs)
			}
		}
		for _, bad := range []string{"gray", "#7F7", "##7F7FA0", "7F7FA00", ""} {
			if _, errs := ParsePlan(plan(bad)); len(errs) != 1 || !strings.Contains(errs[0].Message, c.message) {
				t.Errorf("%s %q: %v, want %s", c.op, bad, errs, c.message)
			}
		}
	}
}
