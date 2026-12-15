package ops

import (
	"errors"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// TestAssignPriorities: given priorities stay, the others follow the
// largest of the sheet's and the given ones, and a priority given twice
// (unless every rule giving it keeps its replaced rule's) or held by a
// rule left on the sheet is refused at its rule.
func TestAssignPriorities(t *testing.T) {
	p := func(n int) *int { return &n }
	for _, c := range []struct {
		given     []*int
		own       []bool
		all, used []int
		want      []int
		bad       string
	}{
		{given: []*int{nil, nil}, all: []int{3, 7, 2}, used: []int{3, 7}, want: []int{8, 9}},
		{given: []*int{p(2), nil}, all: []int{2, 5}, used: []int{5}, want: []int{2, 6}},
		{given: []*int{nil, p(20)}, all: []int{1}, want: []int{21, 20}},
		{given: []*int{p(5)}, all: []int{5}, used: []int{5}, bad: "rules[0].priority"},
		{given: []*int{p(5), nil}, own: []bool{true, false}, all: []int{5}, used: []int{5}, want: []int{5, 6}},
		// Rules of a block sharing a priority each keep it (ClosedXML
		// TemplateWithTableSourcePivotTables.xlsx); was refused before.
		{given: []*int{p(5), p(5)}, own: []bool{true, true}, all: []int{5}, want: []int{5, 5}},
		{given: []*int{p(5), p(5)}, own: []bool{true, false}, all: []int{5}, bad: "rules[1].priority"},
		{given: []*int{p(5), p(5)}, own: []bool{false, true}, all: []int{5}, bad: "rules[1].priority"},
		{given: []*int{p(4), p(4)}, bad: "rules[1].priority"},
		{given: []*int{nil}, all: []int{2147483647}, bad: "rules[0].priority"},
	} {
		got, err := AssignPriorities(c.given, c.own, c.all, c.used)
		var r *Rejection
		switch {
		case c.bad != "":
			if !errors.As(err, &r) || r.Field != c.bad {
				t.Errorf("%v: %v %v, want a refusal at %s", c.all, got, err, c.bad)
			}
		case err != nil || !slices.Equal(got, c.want):
			t.Errorf("%v %v: %v %v, want %v", c.all, c.used, got, err, c.want)
		}
	}
}

// TestSpliceCondFormats: the new block takes the first removed one's
// place, or goes after the last; the others keep their bytes; nothing
// left is "".
func TestSpliceCondFormats(t *testing.T) {
	a := `<conditionalFormatting sqref="A1"><cfRule type="uniqueValues" priority="1"/></conditionalFormatting>`
	b := `<conditionalFormatting sqref="B1"><cfRule type="uniqueValues" priority="2"/></conditionalFormatting>`
	c := `<conditionalFormatting sqref="C1"><cfRule type="uniqueValues" priority="3"/></conditionalFormatting>`
	xml := a + b + c
	blocks, err := sheet.ReadConditionalFormats(xml)
	if err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct {
		remove    []int
		add, want string
	}{
		{nil, "<N/>", a + b + c + "<N/>"},
		{[]int{1, 2}, "<N/>", a + "<N/>"},
		{[]int{0}, "", b + c},
		{[]int{0, 1, 2}, "", ""},
	} {
		if got, err := SpliceCondFormats(xml, blocks, tc.remove, tc.add); err != nil || got != tc.want {
			t.Errorf("%v: %q %v, want %q", tc.remove, got, err, tc.want)
		}
	}
}

// TestCondRuleElement: attributes in CT_CfRule order, defaults left
// out, Excel's forms (CondRuleElement's doc comment cites them).
func TestCondRuleElement(t *testing.T) {
	for _, c := range []struct {
		r    sheet.CFRule
		want string
	}{
		{sheet.CFRule{Type: "cellIs", HasDxf: true, DxfID: 2, Priority: 3, Operator: "greaterThan", AboveAverage: true, Formulas: []string{"2"}},
			`<cfRule type="cellIs" dxfId="2" priority="3" operator="greaterThan"><formula>2</formula></cfRule>`},
		{sheet.CFRule{Type: "top10", HasDxf: true, DxfID: 1, Priority: 1, Bottom: true, HasRank: true, Rank: 4, AboveAverage: true},
			`<cfRule type="top10" dxfId="1" priority="1" bottom="1" rank="4"/>`},
		{sheet.CFRule{Type: "aboveAverage", Priority: 6, StopIfTrue: true, HasStdDev: true, StdDev: 1, EqualAverage: true},
			`<cfRule type="aboveAverage" priority="6" stopIfTrue="1" aboveAverage="0" stdDev="1" equalAverage="1"/>`},
		{sheet.CFRule{Type: "containsText", Priority: 4, Operator: "containsText", Text: `a"<b`, AboveAverage: true, Formulas: []string{`NOT(ISERROR(SEARCH("a""<b",B3)))`}},
			`<x:cfRule type="containsText" priority="4" operator="containsText" text="a&quot;&lt;b"><x:formula>NOT(ISERROR(SEARCH("a""&lt;b",B3)))</x:formula></x:cfRule>`},
	} {
		p := ""
		if c.r.Type == "containsText" {
			p = "x:"
		}
		if got, err := CondRuleElement(p, c.r); err != nil || got != c.want {
			t.Errorf("%s:\n got %s %v\nwant %s", c.r.Type, got, err, c.want)
		}
	}
}

// TestCondBlockElement: a block replacing one at the same areas keeps
// its start and end tags around kept and new rules; an empty old block
// gives its attributes to a new element; a new block is in the sheet's
// prefix.
func TestCondBlockElement(t *testing.T) {
	r := sheet.CFRule{Type: "uniqueValues", Priority: 7, AboveAverage: true}
	xml := `<x:conditionalFormatting xmlns:q="urn:q" sqref="A1" q:k="v"><x:cfRule type="duplicateValues" priority="1"/></x:conditionalFormatting><conditionalFormatting sqref="B1" q:k="w"/>`
	blocks, err := sheet.ReadConditionalFormats(xml)
	if err != nil {
		t.Fatal(err)
	}
	for _, c := range []struct {
		old   int
		rules []CondRuleSource
		want  string
	}{
		{0, []CondRuleSource{{Kept: `<x:cfRule type="duplicateValues" priority="1"/>`}, {Rule: r}},
			`<x:conditionalFormatting xmlns:q="urn:q" sqref="A1" q:k="v"><x:cfRule type="duplicateValues" priority="1"/><x:cfRule type="uniqueValues" priority="7"/></x:conditionalFormatting>`},
		{1, []CondRuleSource{{Rule: r}}, `<conditionalFormatting sqref="B1" q:k="w"><x:cfRule type="uniqueValues" priority="7"/></conditionalFormatting>`},
		{-1, []CondRuleSource{{Rule: r}}, `<x:conditionalFormatting sqref="C1 D2"><x:cfRule type="uniqueValues" priority="7"/></x:conditionalFormatting>`},
	} {
		var got string
		if c.old >= 0 {
			got, err = CondBlockElement("x:", "C1 D2", c.rules, xml, blocks[c.old].Tag, blocks[c.old].End, true)
		} else {
			got, err = CondBlockElement("x:", "C1 D2", c.rules, "", xmlscan.Token{}, 0, false)
		}
		if err != nil || got != c.want {
			t.Errorf("old %d:\n got %s %v\nwant %s", c.old, got, err, c.want)
		}
	}
	if _, err := CondBlockElement("", "A1", []CondRuleSource{{Kept: "<cfRule/>"}}, "", xmlscan.Token{}, 0, false); err == nil {
		t.Error("a kept rule without its block: no error")
	}
}

// TestCondFormatRulesWithoutDocument: what read shows of a stored rule
// passes the rules checked without the document (more formulas than
// the operator takes, up to the schema's three; an empty formula; two
// rules sharing a priority), so a send-back reaches Run, which refuses
// it only when the rule is not kept (TestCondFormatsShared* in apply);
// more than three formulas, a formula without =, formulas on a type
// that takes none, and priority 0 are refused at parse time.
func TestCondFormatRulesWithoutDocument(t *testing.T) {
	set := func(rules string) string {
		return `{"ops":[{"op":"range.set_conditional_format","at":"Budget!A1","rules":` + rules + `}]}`
	}
	for _, c := range []struct {
		rules string
		bad   bool
	}{
		{`[{"type":"cell_is","operator":"between","formulas":["=$D$2","=$E$2","=$F$2"]}]`, false},
		{`[{"type":"cell_is","operator":"less_than","formulas":["=$D$5","=","="]}]`, false},
		{`[{"type":"expression","priority":6,"formulas":["=1"]},{"type":"expression","priority":6,"formulas":["=2"]}]`, false},
		{`[{"type":"cell_is","operator":"between","formulas":["=1"]}]`, false},
		{`[{"type":"cell_is","operator":"between","formulas":["=1","=2","=3","=4"]}]`, true},
		{`[{"type":"expression","formulas":["A1>0"]}]`, true},
		{`[{"type":"duplicate_values","formulas":["=1"]}]`, true},
		{`[{"type":"unique_values","priority":0}]`, true},
	} {
		_, errs := ParsePlan([]byte(set(c.rules)))
		if (len(errs) > 0) != c.bad {
			t.Errorf("%s: %v, want refused %v", c.rules, errs, c.bad)
		}
	}
}
