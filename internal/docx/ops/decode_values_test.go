package ops

import (
	"slices"
	"testing"
)

// TestLengthValueFaults: a length that is a number but not a value the
// field takes (negative where it cannot be, past the bound, not a
// multiple of 0.05pt) breaks a rule, invalid_operation at the field, as
// table and section range errors are; invalid_plan stays for the plan's
// shape (docs/contract.md section 2), such as a string where a number
// goes. All are found with the plan, together, but an indent past the
// bound, which the paragraph may hold already (rulings B64, R5): that is
// found when the operation runs (apply's TestIndentBound).
func TestLengthValueFaults(t *testing.T) {
	plan := `{"change_mode":"direct","ops":[
		{"op":"paragraph.format","at":"0000000A","space_after":-5},
		{"op":"paragraph.format","at":"0000000A","indent_left":1e9},
		{"op":"paragraph.format","at":"0000000A","indent_right":-1e9},
		{"op":"paragraph.format","at":"0000000A","space_before":0.03},
		{"op":"paragraph.format","at":"0000000A","indent_left":0.03},
		{"op":"paragraph.format","at":"0000000A","space_after":"5pt"}]}`
	want := []string{"invalid_operation ops[0].space_after", "invalid_operation ops[3].space_before",
		"invalid_operation ops[4].indent_left", "invalid_plan ops[5].space_after"}
	_, errs := ParsePlan([]byte(plan))
	var got []string
	for _, e := range errs {
		got = append(got, e.Code+" "+e.Path)
	}
	if !slices.Equal(got, want) {
		t.Errorf("\n got %q\nwant %q", got, want)
	}
}
