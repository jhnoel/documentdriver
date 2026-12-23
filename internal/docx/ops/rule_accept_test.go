package ops

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// ruleFix takes the fault out of a rule's refusing example: to in place
// of from, the rest of the operation as it is.
type ruleFix struct{ from, to string }

// ruleFixes are, by a rule's message, the edits that take the fault out
// of its examples. The first whose from an example holds applies, so one
// entry serves the rules several operations share. Values at a bound are
// the bound itself.
var ruleFixes = map[string][]ruleFix{
	// Text and scopes.
	"select must be non-empty":                                                         {{`"select":""`, `"select":"x"`}},
	"occurrence must be positive":                                                      {{`"occurrence":0`, `"occurrence":1`}},
	"occurrence and all exclude each other":                                            {{`"occurrence":1,`, ``}},
	"give at (a paragraph) or all: true (the whole body)":                              {{`"edits"`, `"all":true,"edits"`}},
	"at and all exclude each other":                                                    {{`"all":true,"at":["0000000A"]`, `"at":["0000000A"]`}, {`,"all":true`, ``}},
	"within must be non-empty when given":                                              {{`"within":""`, `"within":"w"`}},
	"occurrence picks a within match; it requires within":                              {{`"occurrence"`, `"within":"w","occurrence"`}},
	"edits must list at least one replacement":                                         {{`"edits":[]`, `"edits":[{"select":"a","with":"b"}]`}},
	"with and html exclude each other; choose one":                                     {{`"with":"y",`, ``}},
	"occurrence requires select":                                                       {{`"occurrence"`, `"select":"x","occurrence"`}},
	"superscript and subscript cannot both be enabled":                                 {{`"subscript":true`, `"subscript":false`}},
	"color must be #RRGGBB":                                                            {{`#abcdef`, `#ABCDEF`}},
	"text.format requires a property":                                                  {{`"select":"x"`, `"select":"x","bold":true`}},
	"text.format clear contains an unknown property":                                   {{`shadow`, `italic`}},
	"font_size must be a multiple of 0.5 between 1 and 1638 points":                    {{`10.25`, `1638`}},
	"select must be non-empty; omit it to bookmark the whole paragraph":                {{`"select":""`, `"select":"x"`}},
	"select must be non-empty; omit it to insert at the start or end of the paragraph": {{`"select":""`, `"select":"x"`}},
	"text.insert takes with (plain text) or html (text, <footnote> and <endnote>)":     {{`"position":"after"`, `"position":"after","with":"y"`}},
	"each edits[N] has a non-empty select, an occurrence of at least 1 when given, and not both all and occurrence": {{`"all":true,"occurrence":2}`, `"occurrence":2}`}},

	// Paragraphs, lists and equations.
	"as must match [A-Za-z_][A-Za-z0-9_]*":                           {{`"1st"`, `"first_1"`}, {`"t-1"`, `"t_1"`}, {`"new rows"`, `"_rows"`}, {`"new columns"`, `"C"`}},
	"an html list must not be empty":                                 {{`"html":[]`, `"html":["x"]`}},
	"at must not be empty":                                           {{`"at":[]`, `"at":["0000000A"]`}},
	"space_before and space_after must be between 0 and 1584 points": {{`1600`, `1584`}},
	indentMsg:                              {{`1584.1`, `1584`}},
	lineSpacingMsg:                         {{`1584.05`, `1584`}},
	lineMultipleMsg:                        {{`132.1`, `132`}},
	"style must be non-empty":              {{`"style":""`, `"style":"Quote"`}},
	"alignment must be justify, not both":  {{`"both"`, `"justify"`}},
	"invalid alignment":                    {{`"start"`, `"left"`}},
	"paragraph.format requires a property": {{`"at":"0000000A"`, `"at":"0000000A","style":"Quote"`}},
	"levels requires a new list with 1..9 definitions covering the selected level":           {{`"level":1`, `"level":0`}},
	"list.set requires paragraphs, level 0..8, start 0..2147483647 and num_id 1..2147483647": {{`"num_id":0`, `"num_id":2147483647`}},
	"list.set remove cannot be combined with list settings":                                  {{`,"level":1`, ``}},
	"unsupported list.set format":                                                            {{`"roman"`, `"upperRoman"`}},
	"format cannot restyle an existing list; create a new list":                              {{`"format":"bullet",`, ``}},
	"latex is LaTeX the equation converter reads (display math unless display is false)":     {{`\\frac{a}`, `\\frac{a}{b}`}},
	"equation must be positive (1-based)":                                                    {{`equation:0`, `equation:1`}},

	// Tables.
	"cells needs count 1":                         {{`"count":2`, `"count":1`}},
	"table.insert dimensions must be 1..100":      {{`"rows":0,"columns":2`, `"rows":100,"columns":100`}},
	"cells has at most rows rows":                 {{`"rows":1`, `"rows":3`}},
	"each row of cells has at most columns cells": {{`"columns":1`, `"columns":2`}},
	"count must be 1..100":                        {{`"count":0`, `"count":1`}, {`"count":101`, `"count":100`}},
	dimensionMsg:                                  {{`1584.05`, `1584`}},
	"column_widths cannot be cleared: the grid must retain its dimensions":   {{`"column_widths"`, `"width"`}},
	"table percentage width must be > 0 and <= 100":                          {{`150`, `100`}},
	"unsupported table border style":                                         {{`groove`, `single`}},
	"border color must be #RRGGBB":                                           {{`"red"`, `"#FF0000"`}},
	"border width must be 0.25..12 points in quarter-point increments":       {{`0.3`, `0.25`}},
	"layout must be autofit or fixed":                                        {{`"auto"`, `"autofit"`}},
	"table alignment must be left, center or right":                          {{`justify`, `center`}},
	"column_widths must contain positive point widths":                       {{`[72,0]`, `[72,0.05]`}},
	"table.format requires a property":                                       {{`"format":{}`, `"format":{"layout":"fixed"}`}},
	"height_rule must be auto, at_least or exact":                            {{`atLeast`, `at_least`}},
	"row.format requires a property":                                         {{`"format":{}`, `"format":{"allow_split":false}`}},
	"cell fill must be #RRGGBB":                                              {{`#fff`, `#FFFFFF`}},
	"vertical_alignment must be top, center or bottom":                       {{`middle`, `center`}},
	"cell.format requires a property":                                        {{`"format":{}`, `"format":{"fill":"#FFFFFF"}`}},
	"row_span and column_span must be positive and cover more than one cell": {{`"column_span":1`, `"column_span":2`}},

	// Sections, headers and footers.
	sectionMsg:                              {{`"section:0"`, `"section:1"`}, {`"1"`, `"section:final"`}},
	marginMsg:                               {{`1600`, `1584`}},
	"section.set_margins requires a margin": {{`"at":"section:1"`, `"at":"section:1","gutter":0`}},
	"page_size must be letter/legal/a4/a3/a5":                                  {{`"A4"`, `"a4"`}},
	"page_size conflicts with width/height":                                    {{`"page_size":"a4",`, ``}},
	"width and height must be supplied together":                               {{`"width":612`, `"width":612,"height":792`}},
	"page dimensions must be >0 and <=1584 points":                             {{`2000`, `1584`}},
	"orientation must be portrait/landscape":                                   {{`"wide"`, `"landscape"`}},
	"columns must be between 1 and 45":                                         {{`46`, `45`}},
	"column_spacing must be between 0 and 1584 points":                         {{`1600`, `1584`}},
	"column_widths requires 1..45 positive widths of at most 1584 points":      {{`[200,0]`, `[200,1584]`}},
	"columns must match column_widths length":                                  {{`"columns":3`, `"columns":2`}},
	"unsupported section break_type":                                           {{`"page"`, `"nextPage"`}, {`"nextpage"`, `"nextPage"`}},
	"unsupported page_number_format":                                           {{`"roman"`, `"lowerRoman"`}},
	"page_number_continue only accepts true; use page_number_start to restart": {{`false`, `true`}},
	"page_number_start must be between 1 and 2147483647":                       {{`"page_number_start":0`, `"page_number_start":2147483647`}},
	"page_number_start conflicts with page_number_continue":                    {{`,"page_number_continue":true`, ``}},
	"section.set_layout requires a property":                                   {{`"at":"section:2"`, `"at":"section:2","columns":1`}},
	"removing a boundary cannot set break_type":                                {{`,"break_type":"nextPage"`, ``}},
	"a property value XML can store; at least one property":                    {{`"document.set_properties"`, `"document.set_properties","title":"T"`}},

	// Comments, bookmarks and revisions.
	"comment text must be non-empty":                                                       {{`"text":""`, `"text":"t"`}},
	"at must be a comment address: comment:N, N the comment's decimal id":                  {{`comment:c1`, `comment:1`}, {`comment:x1`, `comment:1`}, {`"comment:"`, `"comment:0"`}},
	"at must name an existing bookmark as bookmark:Name; read --kind bookmarks lists them": {{`"bookmark:"`, `"bookmark:Old"`}, {`"Mark"`, `"bookmark:Mark"`}},
	"give at (a revision or paragraphs) or all: true; author narrows either":               {{`"author"`, `"all":true,"author"`}},
	"at must name at least one paragraph when given":                                       {{`"at":[]`, `"at":["0000000A"]`}},
	"author narrows all or a list of paragraphs, not one revision":                         {{`"revision:1"`, `["0000000A"]`}},
}

// ruleFixPrefixes are ruleFixes for messages with a long tail, by the
// message's start.
var ruleFixPrefixes = []struct {
	prefix string
	fixes  []ruleFix
}{
	{"each levels[N] has a valid format", []ruleFix{{`"marker_color":"red"},{"format":"roman"`, `"marker_color":"FF0000"},{"format":"lowerRoman"`}}},
	{"delete lists addresses of equations and placeholders", []ruleFix{{`0000000A/table:1`, `0000000A/opaque:1`}, {`0000000A/opaque:0`, `0000000A/opaque:1`}}},
	{"name: a bookmark name starts with a letter", []ruleFix{{`"Clause 4"`, `"Clause_4"`}, {`"_Hidden"`, `"Hidden"`}}},
	{"format.clear lists only", []ruleFix{{`"shading"`, `"borders"`}, {`["width"]`, `["height"]`}}},
	{"at is a table:N address", []ruleFix{{`"table:1/row:1"`, `"table:1"`}, {`"1"`, `"table:1"`}}},
	{"at is a table:N/row:N address", []ruleFix{{`row:0`, `row:1`}, {`"table:1"`, `"table:1/row:1"`}, {`table:1/cell:1`, `$t/row:1`}}},
	{"at is a table:N/column:N address", []ruleFix{{`table:1/row:1`, `table:1/column:1`}, {`column:0`, `column:1`}}},
	{"at is a table:N/row:N/cell:N address", []ruleFix{{`cell:0`, `cell:1`}, {`"table:1/row:1"`, `"table:1/row:1/cell:1"`}}},
}

// withoutFault is r's example with its fault taken out, "" when no edit
// for it is listed.
func withoutFault(r Rule) string {
	fixes := ruleFixes[r.Msg]
	for _, p := range ruleFixPrefixes {
		if strings.HasPrefix(r.Msg, p.prefix) {
			fixes = p.fixes
		}
	}
	for _, f := range fixes {
		if strings.Contains(r.Example, f.from) {
			return strings.Replace(r.Example, f.from, f.to, 1)
		}
	}
	return ""
}

// TestRulesThroughParsePlan: every rule of every operation has a refusing
// and an accepting row through ParsePlan, the contract's entry point. The
// refusing one is the rule's example, refused with the rule's code at its
// path (a Stored rule's is accepted here and refused by the document:
// apply's TestStoredRuleExamples); the accepting one is the example with
// the fault taken out. A rule without an accepting row fails here.
func TestRulesThroughParsePlan(t *testing.T) {
	rules := 0
	parse := func(op string) (*Plan, cli.Errors) {
		return ParsePlan([]byte(`{"author":"Ann","change_mode":"track","ops":[` + op + `]}`))
	}
	for _, d := range Ops {
		for i, r := range d.Rules {
			rules++
			_, errs := parse(r.Example)
			switch path := cli.Join("ops[0]", r.Path); {
			case r.Stored && errs != nil:
				t.Errorf("%s rule %d: refused with the plan: %v", d.Name, i, errs)
			case !r.Stored && len(errs) != 1:
				t.Errorf("%s rule %d: %d errors for %s, want one", d.Name, i, len(errs), r.Example)
			case !r.Stored && errs[0].Code != r.code():
				t.Errorf("%s rule %d: refused with %s, want %s", d.Name, i, errs[0].Code, r.code())
			case !r.Stored && r.Explain == nil && errs[0].Path != path:
				t.Errorf("%s rule %d: refused at %s, want %s", d.Name, i, errs[0].Path, path)
			}
			op := withoutFault(r)
			if op == "" {
				t.Errorf("%s rule %d (%s): no accepting row for %s", d.Name, i, r.Msg, r.Example)
				continue
			}
			p, errs := parse(op)
			if errs != nil {
				t.Errorf("%s rule %d (%s): refused %s %s: %s\n  %s", d.Name, i, r.Msg, errs[0].Code, errs[0].Path, errs[0].Message, op)
				continue
			}
			if r.Bad(p.Ops[0].Spec) {
				t.Errorf("%s rule %d (%s): the accepting row still breaks it: %s", d.Name, i, r.Msg, op)
			}
		}
	}
	t.Logf("%d rules, each with a refusing and an accepting row", rules)
}
