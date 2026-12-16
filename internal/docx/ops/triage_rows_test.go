package ops

import "testing"

// TestContractVerdicts holds the plans whose verdict only docxdriver's
// recorded results asserted, each with the verdict of docs/contract.md
// (rulings B64, B80 to B85). A row is named by the recorded case it
// replaces. A range the document may already lie outside is accepted
// here and refused when the operation runs: those rows are in apply's
// TestContractVerdictsOfTheDocument.
func TestContractVerdicts(t *testing.T) {
	const bad, shape = "invalid_operation ops[0].", "invalid_plan ops[0]."
	para := func(fields string) string { return `{"op":"paragraph.format","at":"0000000A",` + fields + `}` }
	insert := func(at, html string) string {
		if html != "" {
			html = `,"html":` + html
		}
		return `{"op":"paragraph.insert","at":"` + at + `","position":"after"` + html + `}`
	}
	header := func(op, fields string) string { return `{"op":"` + op + `"` + fields + `}` }
	list := func(fields string) string { return `{"op":"list.set","at":["0000000A"],` + fields + `}` }
	checkPlanGroups(t, []planGroup{
		// The plans the contract already decided.
		{`§3 docx values, whole numbers: "occurrence is 1 or more"; §2 "invalid_plan is the plan's shape"`, []planRow{
			{"serde/1", replaceAt("1.5"), shape + "occurrence"},
			{"serde/2", replaceAt("-1"), bad + "occurrence"},
			{"serde/84", replaceAt("1e-7"), shape + "occurrence"},
			{"serde/85", replaceAt("123456789012.5"), shape + "occurrence"},
			{"serde/86", replaceAt("-9223372036854775808"), bad + "occurrence"},
		}},
		{`§3 docx values, lengths: "the JSON number of a multiple of 0.05"; "font_size is whole half-points"`, []planRow{
			{"serde/17", formatText("0.01"), bad + "font_size"},
			{"serde/113", `{"op":"row.format","at":"table:1/row:1","format":{"height":0.07}}`, bad + "format.height"},
			{"serde/118", para(`"indent_left":0.01`), bad + "indent_left"},
			{"valid/29", formatText("12.000000000001"), bad + "font_size"},
		}},
		{`§3 field names: position is "before or after at, for insert ops"`, []planRow{
			{"serde/41", `{"op":"paragraph.insert","at":"0000000A","position":"sideways"}`, shape + "position"},
			{"change_mode.rs:550", `{"op":"paragraph.insert","at":"0000000A","html":"Third claim, revised.","position":"0000000A"}`, shape + "position"},
		}},
		{`§6 "An address outside the forms above is invalid_operation at the field that holds it"`, []planRow{
			{"serde/44", `{"op":"revision.accept","at":"revision:x"}`, bad + "at"},
			{"serde/45", `{"op":"revision.convert_to_formatting","at":"revision:x"}`, bad + "at"},
			{"serde/150", `{"op":"revision.accept","at":"revision:"}`, bad + "at"},
			{"change_mode.rs:604", `{"op":"revision.reject","at":"revision:0000000A"}`, bad + "at"},
			{"serde/182", `{"op":"header.set","at":"section:0","html":"x"},{"op":"bogus"}`, bad + "at"},
		}},
		{`§2 invalid_plan, wrong type; §3 "at is one revision (revision:7) or a list"`, []planRow{
			{"serde/151", `{"op":"revision.accept","at":7}`, shape + "at"},
		}},
		{`§3 "header and footer ops name their section in at"`, []planRow{
			{"valid/71", header("footer.delete", `,"at":"section:1"`), ""},
			{"serde/192", header("header.set", `,"html":"x"`), shape + "at"},
			{"valid/69", header("footer.set", `,"kind":"even","html":"<p>Page <page-number/></p>"`), shape + "at"},
			{"valid/70", header("header.delete", `,"kind":"default"`), shape + "at"},
			{"amendment_format.rs:397", header("header.set", `,"html":"<p>Old header</p>"`), shape + "at"},
			{"amendment_format.rs:404", header("header.set", `,"html":"<p>New header</p>"`), shape + "at"},
			{"change_mode.rs:306", header("header.set", `,"html":"<p>Running header</p><p>Second header line</p>"`), shape + "at"},
			{"change_mode.rs:306#2", header("footer.set", `,"html":"<p>Running footer</p>"`), shape + "at"},
			{"change_mode.rs:361", header("header.set", `,"html":"<p>One</p><p style=\"text-align:center\">Two</p><p>Three</p>"`), shape + "at"},
			{"change_mode.rs:362", header("header.set", `,"kind":"first","html":"<p>Cover header</p>"`), shape + "at"},
			{"change_mode.rs:363", header("header.set", `,"kind":"even","html":"<p>Even header</p>"`), shape + "at"},
			{"change_mode.rs:364", header("footer.set", `,"html":"<p>Page <page-number/> of <page-count/></p>"`), shape + "at"},
			{"change_mode.rs:365", header("footer.set", `,"html":"<p>New footer</p>"`), shape + "at"},
			{"change_mode.rs:366", header("header.delete", ``), shape + "at"},
			{"change_mode.rs:367", header("footer.delete", ``), shape + "at"},
		}},
		{`§3 "text.revise takes at or all: true"`, []planRow{
			{"valid/4", `{"op":"text.revise","edits":[{"select":"a","with":"b","all":true},{"select":"c","with":"","occurrence":2},{"select":"d","with":"e","all":false}]}`, "invalid_plan ops[0]"},
			{"valid/4 with all", `{"op":"text.revise","all":true,"edits":[{"select":"a","with":"b","all":true},{"select":"c","with":"","occurrence":2},{"select":"d","with":"e","all":false}]}`, ""},
		}},
		{`§3 docx values: "Values that are not OOXML tokens, matched exactly as spelled"`, []planRow{
			{"serde/21", para(`"line_spacing":{"mode":"x","value":2}`), shape + "line_spacing.mode"},
			{"serde/27", `{"op":"table.format","at":"table:1","format":{"width":{"unit":"x"}}}`, shape + "format.width.unit"},
			{"serde/143", header("header.set", `,"at":"section:1","kind":"odd","html":"x"`), shape + "kind"},
			{"serde/148", `{"op":"comment.set_status","at":"comment:1","status":"closed"}`, shape + "status"},
			{"valid/40", para(`"style":"Heading 1","alignment":"JUSTIFY","indent_left":-36,"indent_right":0,"first_line_indent":-18.25,"space_before":6,"space_after":0.35,"line_spacing":{"mode":"multiple","value":1.15},"clear":["style"]`), bad + "alignment"},
			{"valid/41", para(`"alignment":"Center","line_spacing":{"mode":"exact","value":14}`), bad + "alignment"},
		}},
		{`§3 docx values: "line_spacing is {mode, value}"; "width of a table or cell is {unit, value}"`, []planRow{
			{"serde/23", para(`"line_spacing":"x"`), shape + "line_spacing"},
			{"serde/106", `{"op":"table.format","at":"table:1","format":{"width":"auto"}}`, shape + "format.width"},
			{"serde/24", para(`"line_spacing":{"mode":"multiple","value":-1.5}`), bad + "line_spacing.value"},
			{"valid/44", para(`"line_spacing":{"mode":"multiple","value":-1e-7}`), bad + "line_spacing.value"},
			{"serde/120", para(`"line_spacing":{"mode":"exact","value":-1}`), bad + "line_spacing.value"},
		}},
		{`§3 docx values, lengths: "from 0 to 1584 points"; a list's level is new, so its indents are judged here`, []planRow{
			{"serde/18", formatText("-1"), bad + "font_size"},
			{"serde/110", `{"op":"table.format","at":"table:1","format":{"padding":{"top":-1}}}`, bad + "format.padding.top"},
			{"serde/131", list(`"levels":[{"format":"decimal","label":"x","indent_left":200000}]`), bad + "levels[0].indent_left"},
		}},
		{`§3 docx values: "html of paragraph.insert is a string, or a list of strings"`, []planRow{
			{"serde/36", insert("table:5", `[1]`), shape + "html"},
			{"serde/138", insert("0000000A", `{"x":1}`), shape + "html"},
			{"typed_api.rs:2601", insert("0000000A", `[1]`), shape + "html"},
			{"a list", insert("0000000A", `["a","b"]`), ""},
		}},
		{`§6 "Numbers in addresses have no sign and no leading zero"`, []planRow{
			{"serde/37", insert("table:+05", ""), bad + "at"},
			{"valid/22", `{"op":"row.format","at":"$t/row:+1","format":{"clear":["allow_split"]}}`, bad + "at"},
			{"valid/56", insert("table:007", ""), bad + "at"},
			{"valid/76", `{"op":"comment.delete","at":"comment:007"}`, bad + "at"},
			{"valid/83", `{"op":"revision.accept","at":"revision:0042"}`, bad + "at"},
		}},
		{`§3 docx values, whole numbers: "count of rows or columns, and rows and columns of table.insert, are 1 to 100"`, []planRow{
			{"valid/7", `{"op":"row.insert","at":"table:1/row:1","position":"before","count":100,"as":"rows"}`, ""},
			{"valid/15", `{"op":"table.insert","at":"0000000A","position":"before","rows":100,"columns":100}`, ""},
			{"valid/15 and one more", `{"op":"table.insert","at":"0000000A","position":"before","rows":100,"columns":101}`, bad + "columns"},
		}},
		{`§3 docx values, whole numbers: "(1.0 is 1), up to 9007199254740991"; "level and restart_after are 0 to 8"; "start is 0 to 2147483647"`, []planRow{
			{"serde/82", replaceAt("1.0"), ""},
			{"serde/83", replaceAt("-0.0"), bad + "occurrence"},
			{"serde/3", replaceAt("4294967296"), ""},
			{"serde/4", replaceAt("1e+20"), bad + "occurrence"},
			{"serde/87", replaceAt("18446744073709551616"), bad + "occurrence"},
			{"serde/43", list(`"level":300`), bad + "level"},
			{"serde/130", list(`"levels":[{"format":"decimal","label":"x","restart_after":256}]`), bad + "levels[0].restart_after"},
			{"valid/3", replaceAt("4294967295"), ""},
			{"valid/51", `{"op":"list.set","at":["0000000A","$b"],"format":"lowerRoman","level":8,"start":2147483647}`, ""},
		}},
	})
}

// TestBaseForm: base is a hash in the one form read prints (contract
// section 5: "base is sha256: and the hex SHA-256 of the file's bytes").
func TestBaseForm(t *testing.T) {
	const hex63 = "000000000000000000000000000000000000000000000000000000000000000"
	for _, c := range []struct{ name, base, want string }{
		{"serde/53, two digits", "sha256:AA", "invalid_plan base"},
		{"serde/172, 63 digits", "sha256:" + hex63, "invalid_plan base"},
		{"serde/173, not hex", "sha256:" + hex63 + "g", "invalid_plan base"},
		{"serde/174, another prefix", "SHA256:" + hex63 + "0", "invalid_plan base"},
		{"the form", "sha256:" + hex63 + "0", ""},
	} {
		got := ""
		if _, errs := ParsePlan([]byte(`{"base":"` + c.base + `","author":"Ann","change_mode":"track","ops":[{"op":"paragraph.delete","at":["0000000A"]}]}`)); errs != nil {
			got = errs[0].Code + " " + errs[0].Path
		}
		if got != c.want {
			t.Errorf("%s: got %q, want %q", c.name, got, c.want)
		}
	}
}
