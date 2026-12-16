package ops

import "testing"

// TestPlanStatesItsTarget: a header or footer op names its section, and
// text.revise a paragraph or the whole body (ruling B83).
func TestPlanStatesItsTarget(t *testing.T) {
	const missing = "invalid_plan ops[0].at"
	revise := func(target string) string {
		return `{"op":"text.revise",` + target + `"edits":[{"select":"a","with":"b"}]}`
	}
	checkPlanGroups(t, []planGroup{
		{`§3 "header and footer ops name their section in at"`, []planRow{
			{"header.set without at", `{"op":"header.set","html":"x"}`, missing},
			{"header.set", `{"op":"header.set","at":"section:final","html":"<p>x</p>"}`, ""},
			{"footer.set without at", `{"op":"footer.set","html":"x"}`, missing},
			{"footer.set", `{"op":"footer.set","at":"section:final","html":"<p>x</p>"}`, ""},
			{"header.delete without at", `{"op":"header.delete","kind":"first"}`, missing},
			{"header.delete", `{"op":"header.delete","at":"section:1"}`, ""},
			{"footer.delete without at", `{"op":"footer.delete"}`, missing},
			{"footer.delete", `{"op":"footer.delete","at":"section:1"}`, ""},
		}},
		{`§3 "text.revise takes at or all: true"`, []planRow{
			{"neither", revise(""), "invalid_plan ops[0]"},
			{"all false", revise(`"all":false,`), "invalid_plan ops[0]"},
			{"within alone", revise(`"within":"w",`), "invalid_plan ops[0]"},
			{"at", revise(`"at":"0000000A",`), ""},
			{"all", revise(`"all":true,`), ""},
			{"within and all", revise(`"within":"w","all":true,`), ""},
			{"both", revise(`"at":"0000000A","all":true,`), "invalid_operation ops[0].all"},
		}},
	})
}
