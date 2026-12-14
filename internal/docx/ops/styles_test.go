package ops

import "testing"

// TestPlanStyles checks the public decoder and canonical preview input.
func TestPlanStyles(t *testing.T) {
	for _, tc := range []struct{ mode, styles, field string }{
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
		key := p.PreviewKey()
		p.Styles = nil
		if p.PreviewKey() == key {
			t.Fatal("styles not covered by preview")
		}
	}
}
