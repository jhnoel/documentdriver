package docxcli

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestApplyMalformedAddresses: a paragraph address that is not in the
// contract's grammar (§6) is an invalid_operation at its field, as in
// the other three tools, found with the plan and reported together; the
// message says what a paragraph address is, never that a valid alias
// name is wrong.
func TestApplyMalformedAddresses(t *testing.T) {
	doc := rich(t)
	plan := `{"change_mode":"direct","author":"A","ops":[
	  {"op":"text.replace","at":"$t/row:1","select":"a","with":"b"},
	  {"op":"comment.add","at":"$t~2","select":"a","text":"x"},
	  {"op":"text.replace","at":"zz","select":"a","with":"b"},
	  {"op":"text.replace","at":"0a1b2c3d","select":"a","with":"b"},
	  {"op":"text.replace","at":"$","select":"a","with":"b"},
	  {"op":"list.set","at":["00000001","0000001"],"format":"bullet"},
	  {"op":"paragraph.insert","at":"table:x","position":"after","html":"<p>x</p>"},
	  {"op":"paragraph.insert","at":"00000001~1","position":"after","html":"<p>x</p>"},
	  {"op":"text.replace","at":"00000001","select":"a","with":"b","bogus":1}]}`
	code, _, errs := applyPlan(t, doc, plan, "--dry-run")
	var got []string
	for _, e := range errs {
		got = append(got, e.Code+" "+e.Path)
		if e.Code == cli.CodeInvalidOperation && (strings.Contains(e.Message, "alias must match") || !strings.Contains(e.Message, "address")) {
			t.Errorf("%s: %q does not say what an address is", e.Path, e.Message)
		}
	}
	want := []string{
		"invalid_operation ops[0].at", "invalid_operation ops[1].at", "invalid_operation ops[2].at",
		"invalid_operation ops[3].at", "invalid_operation ops[4].at", "invalid_operation ops[5].at[1]",
		"invalid_operation ops[6].at", "invalid_operation ops[7].at", "invalid_plan ops[8].bogus",
	}
	if code != 1 || strings.Join(got, "; ") != strings.Join(want, "; ") {
		t.Fatalf("exit %d\n got %v\nwant %v\n%+v", code, got, want, errs)
	}
}

// TestApplyMissingAddresses: a well-formed address that names nothing in
// the document is not_found at its field.
func TestApplyMissingAddresses(t *testing.T) {
	doc := rich(t)
	for _, c := range []struct{ op, path string }{
		{`{"op":"text.replace","at":"0A1B2C3D","select":"a","with":"b"}`, "ops[0].at"},
		{`{"op":"text.replace","at":"00000001~5","select":"a","with":"b"}`, "ops[0].at"},
		{`{"op":"table.delete","at":"table:99"}`, "ops[0].at"},
	} {
		code, _, errs := applyPlan(t, doc, `{"change_mode":"direct","ops":[`+c.op+`]}`, "--dry-run")
		if code != 1 || len(errs) != 1 || errs[0].Code != cli.CodeNotFound || errs[0].Path != c.path {
			t.Errorf("%s: exit %d %+v, want not_found at %s", c.op, code, errs, c.path)
		}
	}
}
