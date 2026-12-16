package ops

import (
	"strings"
	"testing"
)

// The tests here hold the decisions in which a docx plan differs from
// docxdriver's (Differences), each by the contract sentence behind it,
// with no reference to that program.

// TestPlanRefusesPositionalForm: an object is written as an object
// (section 3: "A plan is one JSON object"; section 2, invalid_plan:
// wrong type), never as a list of its values.
func TestPlanRefusesPositionalForm(t *testing.T) {
	checkPlanGroups(t, []planGroup{{`§3 "A plan is one JSON object"; §2 invalid_plan, wrong type`, []planRow{
		{"an op", `["paragraph.delete",["0000000A"]]`, "invalid_plan ops[0]"},
		{"a nested format", `{"op":"table.format","at":"table:1","format":["fixed"]}`, "invalid_plan ops[0].format"},
		{"line_spacing", `{"op":"paragraph.format","at":"0000000A","line_spacing":["multiple",2]}`, "invalid_plan ops[0].line_spacing"},
		{"an edit", `{"op":"text.revise","at":"0000000A","edits":[["a","b"]]}`, "invalid_plan ops[0].edits[0]"},
	}}})
	if _, errs := ParsePlan([]byte(`["Ann","track",[]]`)); len(errs) == 0 || errs[0].Code != "invalid_plan" || errs[0].Path != "" {
		t.Errorf("a plan that is a list: %v", errs)
	}
}

// TestPlanRefusesEnumAsMap: an enumerated value is a string.
func TestPlanRefusesEnumAsMap(t *testing.T) {
	checkPlanGroups(t, []planGroup{{`§3 docx values: enumerated values are spelled as strings; §2 invalid_plan, wrong type`, []planRow{
		{"highlight", `{"op":"text.format","at":"0000000A","select":"x","highlight":{"red":null}}`, "invalid_plan ops[0].highlight"},
		{"position", `{"op":"paragraph.insert","at":"0000000A","position":{"after":null}}`, "invalid_plan ops[0].position"},
	}}})
	if _, errs := ParsePlan([]byte(`{"author":"Ann","change_mode":{"track":null},"ops":[{"op":"paragraph.delete","at":["0000000A"]}]}`)); len(errs) == 0 || errs[0].Code != "invalid_plan" || errs[0].Path != "change_mode" {
		t.Errorf("change_mode as a map: %v", errs)
	}
}

// TestPlanRefusesMembersBesideTag: a key the chosen form does not take
// is an unknown key.
func TestPlanRefusesMembersBesideTag(t *testing.T) {
	checkPlanGroups(t, []planGroup{{`§3 "Unknown keys are errors at every level."`, []planRow{
		{"a value beside auto", `{"op":"table.format","at":"table:1","format":{"width":{"unit":"auto","value":3}}}`, "invalid_plan ops[0].format.width.value"},
		{"auto alone", `{"op":"table.format","at":"table:1","format":{"width":{"unit":"auto"}}}`, ""},
		{"a key of no op", `{"op":"table.delete","at":"table:1","x":1}`, "invalid_plan ops[0].x"},
	}}})
}

// TestEquationReplaceTakesLaTeX: an equation is LaTeX, at its address.
func TestEquationReplaceTakesLaTeX(t *testing.T) {
	checkPlanGroups(t, []planGroup{{`§3 "equation.replace takes latex; MathML is refused."; §6 equation "1-based"`, []planRow{
		{"latex", `{"op":"equation.replace","at":"0000000A/equation:2","latex":"x^2"}`, ""},
		{"mathml", `{"op":"equation.replace","at":"0000000A/equation:2","mathml":"<math/>"}`, "invalid_plan ops[0].mathml"},
		{"malformed LaTeX", `{"op":"equation.replace","at":"0000000A","latex":"\\frac{a}"}`, "invalid_operation ops[0].latex"},
		{"equation 0", `{"op":"equation.replace","at":"0000000A/equation:0","latex":"x"}`, "invalid_operation ops[0].at"},
	}}})
}

// TestSectionOpsTakeAt: a section is named by at alone.
func TestSectionOpsTakeAt(t *testing.T) {
	layout := func(target string) string { return `{"op":"section.set_layout",` + target + `,"columns":2}` }
	checkPlanGroups(t, []planGroup{{`§3 "section, header and footer ops take at"; §6 section`, []planRow{
		{"a paragraph's", layout(`"at":"section:0A1B2C3D"`), ""},
		{"a number", layout(`"at":"section:1"`), ""},
		{"final", layout(`"at":"section:final"`), ""},
		{"0", layout(`"at":"section:0"`), "invalid_operation ops[0].at"},
		{"section", layout(`"section":1`), "invalid_plan ops[0].section"},
		{"section_handle", layout(`"section_handle":"section:final"`), "invalid_plan ops[0].section_handle"},
	}}})
}

// TestPlanRefusesNull: a field is left out, never null; and one docx row
// each for the other faults of an op's shape.
func TestPlanRefusesNull(t *testing.T) {
	checkPlanGroups(t, []planGroup{
		{"§3 \"`null` is not a value: leave a field out\"", []planRow{
			{"occurrence", replaceAt("null"), "invalid_plan ops[0].occurrence"},
			{"as", `{"op":"paragraph.insert","at":"0000000A","position":"after","as":null}`, "invalid_plan ops[0].as"},
			{"line_spacing", `{"op":"paragraph.format","at":"0000000A","line_spacing":null}`, "invalid_plan ops[0].line_spacing"},
			{"kind", `{"op":"header.set","at":"section:1","html":"x","kind":null}`, "invalid_plan ops[0].kind"},
			{"bold", `{"op":"text.format","at":"0000000A","select":"x","bold":null}`, "invalid_plan ops[0].bold"},
		}},
		{`§2 invalid_plan: the plan's shape is wrong`, []planRow{
			{"unknown field", `{"op":"paragraph.delete","at":["0000000A"],"force":true}`, "invalid_plan ops[0].force"},
			{"missing field", `{"op":"text.replace","at":"0000000A","select":"x"}`, "invalid_plan ops[0].with"},
			{"wrong type", `{"op":"text.replace","at":"0000000A","select":"x","with":1}`, "invalid_plan ops[0].with"},
			{"a number for op", `{"op":0}`, "invalid_plan ops[0].op"},
			{"a number for kind", `{"op":"header.set","at":"section:1","html":"x","kind":3}`, "invalid_plan ops[0].kind"},
		}},
	})
	for _, c := range []struct{ fields, want string }{
		{`"author":null,"change_mode":"track"`, "invalid_plan author"},
		{`"author":"Ann","change_mode":null`, "invalid_plan change_mode"},
		{`"author":"Ann","change_mode":"track","styles":null`, "invalid_plan styles"},
		{`"author":1,"change_mode":"track"`, "invalid_plan author"},
		{`"author":"Ann"`, "invalid_plan change_mode"},
	} {
		if _, errs := ParsePlan([]byte(`{` + c.fields + `,"ops":[{"op":"text.replace","at":"0000000A","select":"x","with":"y"}]}`)); len(errs) == 0 || errs[0].Code+" "+errs[0].Path != c.want {
			t.Errorf("{%s}: %v, want %s", c.fields, errs, c.want)
		}
	}
}

// TestPlanRefusesDuplicateKeys: which of two values was meant cannot be
// known (section 3: "Duplicate keys are errors."; section 2,
// invalid_json: "or has a duplicate key").
func TestPlanRefusesDuplicateKeys(t *testing.T) {
	for _, op := range []string{
		`{"op":"text.replace","at":"0000000A","select":"x","select":"z","with":"y"}`,
		`{"op":"text.replace","at":"0000000A","at":"0000000B","select":"x","with":"y"}`,
		`{"op":"text.replace","op":"text.replace","at":"0000000A","select":"x","with":"y"}`,
	} {
		if got := planVerdict(op); !strings.HasPrefix(got, "invalid_json") {
			t.Errorf("%s: got %q, want invalid_json", op, got)
		}
	}
}

// TestPlanNestingLimit: section 3, "A plan nested more than 128 levels
// deep is invalid_json." At the limit the text is JSON, and refused for
// what it is: no plan.
func TestPlanNestingLimit(t *testing.T) {
	for _, c := range []struct {
		depth int
		want  string
	}{{128, "invalid_plan"}, {129, "invalid_json"}, {100000, "invalid_json"}} {
		_, errs := ParsePlan([]byte(strings.Repeat("[", c.depth) + strings.Repeat("]", c.depth)))
		if len(errs) == 0 || errs[0].Code != c.want || errs[0].Path != "" {
			t.Errorf("%d levels: %v, want %s", c.depth, errs, c.want)
		}
	}
}

// TestStoredParagraphIDsAreAddresses: an id outside the range ECMA-376
// allows is still an address. That one no paragraph holds is not_found
// is apply's TestUnheldParagraphID.
func TestStoredParagraphIDsAreAddresses(t *testing.T) {
	var rows []planRow
	for _, id := range []string{"00000000", "80000000", "87654321", "FFFFFFFF"} {
		rows = append(rows, planRow{id, `{"op":"paragraph.format","at":"` + id + `","alignment":"center"}`, ""})
	}
	checkPlanGroups(t, []planGroup{{`§6 "it is still the paragraph's address, and a plan takes it"`, rows}})
}

// TestMalformedAddressIsInvalidOperation: an address outside section 6's
// forms is a value fault at its field, found with the plan's others.
func TestMalformedAddressIsInvalidOperation(t *testing.T) {
	var rows []planRow
	insert := func(at string) string {
		return `{"op":"paragraph.insert","at":"` + at + `","position":"after","html":"x"}`
	}
	for _, at := range []string{"0000000a", "0000000G", "", "$", "$1x", "1", "ID", "table:0", "table:", "table:-1", "table: 1", "table:4294967296"} {
		rows = append(rows, planRow{"anchor " + at, insert(at), "invalid_operation ops[0].at"})
	}
	rows = append(rows,
		planRow{"in a list", `{"op":"paragraph.delete","at":["1"]}`, "invalid_operation ops[0].at[0]"},
		planRow{"an equation's", `{"op":"equation.delete","at":"0000000A/equation:x"}`, "invalid_operation ops[0].at"})
	checkPlanGroups(t, []planGroup{{`§6 "An address outside the forms above is invalid_operation at the field that holds it"`, rows}})

	_, errs := ParsePlan([]byte(`{"author":"Ann","change_mode":"track","ops":[` + insert("ID") + `,{"op":"paragraph.delete","at":["0000000A"],"x":1}]}`))
	if len(errs) != 2 || errs[0].Path != "ops[0].at" || errs[1].Path != "ops[1].x" {
		t.Errorf("with the plan's other faults: %v", errs)
	}
}

// TestRevisionOpsNeedAtOrAll: a revision op states what it settles.
func TestRevisionOpsNeedAtOrAll(t *testing.T) {
	var rows []planRow
	for _, op := range []string{"revision.accept", "revision.reject", "revision.convert_to_formatting"} {
		neither := "invalid_operation ops[0]"
		if op != "revision.convert_to_formatting" {
			neither = "invalid_operation ops[0].at"
			rows = append(rows, planRow{op + " author alone", `{"op":"` + op + `","author":"Ann"}`, neither})
		}
		rows = append(rows,
			planRow{op + " neither", `{"op":"` + op + `"}`, neither},
			planRow{op + " both", `{"op":"` + op + `","at":"revision:1","all":true}`, "invalid_operation ops[0].all"},
			planRow{op + " all", `{"op":"` + op + `","all":true}`, ""},
			planRow{op + " one", `{"op":"` + op + `","at":"revision:1"}`, ""})
	}
	checkPlanGroups(t, []planGroup{{"§3 \"revision ops take `at` or `all: true`, not both\"", rows}})
}

// TestWordLengthBounds: a length is bounded by what Word stores.
func TestWordLengthBounds(t *testing.T) {
	var sizes, lengths []planRow
	for _, v := range []string{"0.05", "0.1", "0.15", "0.5", "1.15", "-0", "0", "1638.5", "1e15", "1e300", "1.2e29"} {
		sizes = append(sizes, planRow{v, formatText(v), "invalid_operation ops[0].font_size"})
	}
	for _, v := range []string{"1", "1.5", "1638"} {
		sizes = append(sizes, planRow{v, formatText(v), ""})
	}
	for _, f := range []string{"space_before", "space_after"} {
		lengths = append(lengths, planRow{f, formatPara(f, "1584.05"), "invalid_operation ops[0]." + f}, planRow{f, formatPara(f, "1584"), ""})
	}
	for _, f := range []string{"top", "right", "bottom", "left", "header", "footer", "gutter"} {
		op := func(v string) string {
			return `{"op":"section.set_margins","at":"section:1","` + f + `":` + v + `}`
		}
		lengths = append(lengths, planRow{f, op("1584.05"), "invalid_operation ops[0]." + f}, planRow{f, op("1584"), ""})
	}
	checkPlanGroups(t, []planGroup{
		{`§3 docx values, lengths: "font_size is whole half-points from 1 to 1638 points"`, sizes},
		{`§3 docx values, lengths: "from 0 to 1584 points"`, lengths},
	})
}
