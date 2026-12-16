package ops

import "testing"

// replaceAt, formatText and formatPara are operations with one field of
// the row's own.
func replaceAt(occurrence string) string {
	return `{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":` + occurrence + `}`
}

func formatText(size string) string {
	return `{"op":"text.format","at":"0000000A","select":"x","font_size":` + size + `}`
}

func formatPara(field, v string) string {
	return `{"op":"paragraph.format","at":"0000000A","` + field + `":` + v + `}`
}

func spacing(mode, v string) string {
	return formatPara("line_spacing", `{"mode":"`+mode+`","value":`+v+`}`)
}

// TestPlanValues: a number of the wrong kind is the plan's shape, one
// with a wrong sign, range or step is a value (rulings B81, B84). A range
// the document's own value may lie outside (Rule.Stored) is accepted
// here and judged by the document: apply's TestStoredValues.
func TestPlanValues(t *testing.T) {
	const at = "invalid_operation ops[0]."
	count := func(n string) string {
		return `{"op":"row.insert","at":"table:1/row:1","position":"after","count":` + n + `}`
	}
	level := func(fields string) string { return `{"op":"list.set","at":["0000000A"],` + fields + `}` }
	levels := func(field string) string { return level(`"levels":[{"format":"decimal","label":"%1.",` + field + `}]`) }
	checkPlanGroups(t, []planGroup{
		{`§2 "a number of the right kind with a wrong sign, range or step is invalid_operation at its field"; §3 "Whole numbers"`, []planRow{
			{"a fraction", replaceAt("1.5"), "invalid_plan ops[0].occurrence"},
			{"a small fraction", replaceAt("1e-7"), "invalid_plan ops[0].occurrence"},
			{"a string", replaceAt(`"1"`), "invalid_plan ops[0].occurrence"},
			{"negative", replaceAt("-1"), at + "occurrence"},
			{"zero", replaceAt("0"), at + "occurrence"},
			{"negative zero", replaceAt("-0.0"), at + "occurrence"},
			{"1.0 is 1", replaceAt("1.0"), ""},
			{"no upper bound", replaceAt("4294967296"), ""},
			{"the largest exact", replaceAt("9007199254740991"), ""},
			{"one past it", replaceAt("9007199254740992"), at + "occurrence"},
			{"1e20", replaceAt("1e20"), at + "occurrence"},
			{"past a float", replaceAt("1e400"), at + "occurrence"},
		}},
		{`§3 "Lengths in docx plans are points, multiples of 0.05"`, []planRow{
			{"font size step", formatText("0.01"), at + "font_size"},
			{"font size sign", formatText("-1"), at + "font_size"},
			{"font size beside a half point", formatText("12.000000000001"), at + "font_size"},
			{"half point", formatText("12.5"), ""},
			{"indent step", formatPara("indent_left", "0.01"), at + "indent_left"},
			{"height step", `{"op":"row.format","at":"table:1/row:1","format":{"height":0.07}}`, at + "format.height"},
			{"padding sign", `{"op":"table.format","at":"table:1","format":{"padding":{"top":-1}}}`, at + "format.padding.top"},
			{"percent past a float", `{"op":"table.format","at":"table:1","format":{"width":{"unit":"percent","value":1e400}}}`, at + "format.width.value"},
			{"0.15", formatPara("space_before", "0.15"), ""},
			{"0.35", formatPara("space_before", "0.35"), ""},
			{"1584", formatPara("space_before", "1584"), ""},
			{"1584.05", formatPara("space_before", "1584.05"), at + "space_before"},
			{"0.15 and a little", formatPara("space_before", "0.1500000000001"), at + "space_before"},
		}},
		{`§3 "line_spacing is {mode, value}"`, []planRow{
			{"exact sign", spacing("exact", "-1"), at + "line_spacing.value"},
			{"multiple sign", spacing("multiple", "-1.5"), at + "line_spacing.value"},
			{"multiple just below zero", spacing("multiple", "-1e-7"), at + "line_spacing.value"},
			{"multiple", spacing("multiple", "1.15"), ""},
			{"multiple at the bound", spacing("multiple", "132"), ""},
		}},
		{`§3 "level and restart_after are 0 to 8"; "start is 0 to 2147483647"`, []planRow{
			{"level 8", level(`"level":8`), ""},
			{"level 9", level(`"level":9`), at + "level"},
			{"level 300", level(`"level":300`), at + "level"},
			{"restart_after 256", levels(`"restart_after":256`), at + "levels[0].restart_after"},
			{"start 0", level(`"start":0`), ""},
			{"start at the bound", level(`"start":2147483647`), ""},
			{"start past it", level(`"start":2147483648`), at + "start"},
			{"a level's start at the bound", levels(`"start":2147483647`), ""},
			{"a level's start past it", levels(`"start":2147483648`), at + "levels[0].start"},
		}},
		{`§3 "count, rows and columns are 1 to 100"`, []planRow{
			{"100", count("100"), ""},
			{"101", count("101"), at + "count"},
			{"0", count("0"), at + "count"},
		}},
		{`§3 "Enumerated values that are OOXML tokens are spelled as in OOXML"`, []planRow{
			{"JUSTIFY", formatPara("alignment", `"JUSTIFY"`), at + "alignment"},
			{"Center", formatPara("alignment", `"Center"`), at + "alignment"},
			{"center", formatPara("alignment", `"center"`), ""},
		}},
	})
}
