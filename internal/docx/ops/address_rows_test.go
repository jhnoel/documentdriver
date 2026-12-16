package ops

import "testing"

// TestAddressNumbers: a number in an address is written one way, the way
// read shows it (ruling B82).
func TestAddressNumbers(t *testing.T) {
	const bad = "invalid_operation ops[0].at"
	para := func(at string) string {
		return `{"op":"paragraph.insert","at":"` + at + `","position":"after","html":"x"}`
	}
	row := func(at string) string {
		return `{"op":"row.format","at":"` + at + `","format":{"height":20}}`
	}
	accept := func(at string) string { return `{"op":"revision.accept","at":"` + at + `"}` }
	comment := func(at string) string { return `{"op":"comment.delete","at":"` + at + `"}` }
	equation := func(at string) string { return `{"op":"equation.delete","at":"` + at + `"}` }
	section := func(at string) string { return `{"op":"section.set_margins","at":"` + at + `","top":72}` }
	checkPlanGroups(t, []planGroup{
		{`§6 "Numbers in addresses have no sign and no leading zero."`, []planRow{
			{"table anchor", para("table:7"), ""},
			{"table anchor, zeros", para("table:007"), bad},
			{"table anchor, sign", para("table:+5"), bad},
			{"table anchor, both", para("table:+05"), bad},
			{"row", row("table:1/row:10"), ""},
			{"row, zero", row("table:1/row:01"), bad},
			{"row of an alias, sign", row("$t/row:+1"), bad},
			{"row of a table with zeros", row("table:01/row:1"), bad},
			{"comment", comment("comment:7"), ""},
			{"comment 0", comment("comment:0"), ""},
			{"comment, zeros", comment("comment:007"), bad},
			{"comment, sign", comment("comment:+7"), bad},
			{"revision", accept("revision:42"), ""},
			{"revision 0", accept("revision:0"), ""},
			{"repeated revision 0", accept("revision:0~2"), ""},
			{"revision, zeros", accept("revision:0042"), bad},
			{"revision, two zeros", accept("revision:00"), bad},
			{"revision, sign", accept("revision:+42"), bad},
			{"repeat, zero", accept("revision:42~02"), bad},
			{"section", section("section:2"), ""},
			{"section, zero", section("section:02"), bad},
			{"section, sign", section("section:+2"), bad},
			{"section, a paragraph id of digits", section("section:00000002"), ""},
			{"equation", equation("0000000A/equation:2"), ""},
			{"equation, zero", equation("0000000A/equation:02"), bad},
			{"equation, sign", equation("0000000A/equation:+2"), bad},
			{"equation of a malformed paragraph", equation("0000000a/equation:2"), bad},
		}},
	})
}
