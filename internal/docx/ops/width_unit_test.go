package ops

import (
	"strings"
	"testing"
)

// TestWidthUnits: a width's unit pt or percentage is the plan with points
// or percent, a width without one is told the units, and any other is
// refused.
func TestWidthUnits(t *testing.T) {
	plan := func(op, at, width string) string {
		return `{"author":"Ann","change_mode":"track","ops":[{"op":"` + op + `","at":"` + at + `","format":{"width":` + width + `}}]}`
	}
	for op, at := range map[string]string{"table.format": "table:1", "cell.format": "table:1/row:1/cell:1"} {
		for unit, standard := range map[string]string{"pt": "points", "percentage": "percent"} {
			got, errs := ParsePlan([]byte(plan(op, at, `{"unit":"`+unit+`","value":50}`)))
			want, _ := ParsePlan([]byte(plan(op, at, `{"unit":"`+standard+`","value":50}`)))
			if len(errs) > 0 || got.CanonicalJSON() != want.CanonicalJSON() {
				t.Errorf("%s %s: %v", op, unit, errs)
			}
		}
		for width, want := range map[string]string{
			`{"value":50}`:            `missing field "unit" (auto, points or percent)`,
			`{"unit":"px","value":5}`: `"px" is not one of auto, points, percent`,
			`{"unit":5,"value":5}`:    `found a number`,
		} {
			_, errs := ParsePlan([]byte(plan(op, at, width)))
			if len(errs) != 1 || !strings.Contains(errs[0].Message, want) || errs[0].Path != "ops[0].format.width.unit" {
				t.Errorf("%s %s: %v, want %s", op, width, errs, want)
			}
		}
	}
}
