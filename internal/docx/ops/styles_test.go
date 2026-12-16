package ops

import (
	"strings"
	"testing"
)

// TestPlanStyles checks the public decoder and canonical JSON.
func TestPlanStyles(t *testing.T) {
	for _, tc := range []struct{ mode, styles, field string }{
		{"direct", `[{"type":"character","id":"Key","css":"color:#123456"}]`, ""},
		{"direct", `[{"type":"character","id":"Key","css":"background-color:#FFFF00"}]`, ""},
		{"direct", `[{"type":"table","id":"Key","css":"color:#123456"}]`, "styles[0].type"},
		{"direct", `[{"type":"character","id":"Key","css":"margin-top:2pt"}]`, "styles[0].css"},
		{"direct", `[{"based_on":"","id":"Key","css":"color:#123456"}]`, "styles[0].based_on"},
		{"direct", `[{"id":"Callout","css":"color:#123456"}]`, ""},
		{"track", `[{"id":"Callout","css":"color:#123456"}]`, "styles"},
		{"direct", `[{"id":"A","css":"color:broken"}]`, "styles[0].css"},
		{"direct", `[{"id":"A","css":"margin-top:1pt"},{"id":"a","css":"margin-top:2pt"}]`, "styles[1].id"},
		{"direct", `[{"id":"A","css":"white-space:pre"}]`, "styles[0].css"},
		{"direct", `[{"id":"A","css":null}]`, "styles[0].css"},
	} {
		p, errs := ParsePlan([]byte(`{"author":"Ann","change_mode":"` + tc.mode + `","styles":` + tc.styles + `,"ops":[{"op":"paragraph.format","at":"0000000A","style":"Callout"}]}`))
		if tc.field != "" {
			if len(errs) == 0 || errs[0].Path != tc.field {
				t.Errorf("%s: %v", tc.styles, errs)
			}
			continue
		}
		if len(errs) > 0 || len(p.Styles) != 1 {
			t.Fatal(errs)
		}
		with := p.CanonicalJSON()
		p.Styles = nil
		if p.CanonicalJSON() == with {
			t.Fatal("canonical JSON leaves the styles out")
		}
	}
}

// TestParagraphTargetDecoder checks the array shape, paths and canonical form.
func TestParagraphTargetDecoder(t *testing.T) {
	for _, tc := range []struct{ at, path string }{
		{`[]`, "ops[0].at"}, {`["0000000A","bad"]`, "ops[0].at[1]"}, {`["0000000A"]`, ""}, {`"0000000A"`, ""},
	} {
		p, errs := ParsePlan([]byte(`{"change_mode":"direct","ops":[{"op":"paragraph.format","at":` + tc.at + `,"alignment":"right"}]}`))
		if tc.path != "" {
			if len(errs) == 0 || errs[0].Path != tc.path {
				t.Errorf("%s: %v", tc.at, errs)
			}
		} else if len(errs) > 0 || !strings.Contains(string(p.CanonicalJSON()), `"at":`+tc.at) {
			t.Errorf("%s: %v", tc.at, errs)
		}
	}
}
