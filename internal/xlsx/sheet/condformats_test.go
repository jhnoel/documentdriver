package sheet

import (
	"slices"
	"testing"
)

// TestReadConditionalFormats: blocks and rules in order, spans, decoded
// attributes and defaults, formulas, visual children, and what makes a
// block or rule opaque.
func TestReadConditionalFormats(t *testing.T) {
	b1 := `<conditionalFormatting sqref="A1:A10 C2"><cfRule type="cellIs" dxfId="2" priority="3" operator="between" stopIfTrue="1"><formula>1</formula><formula><![CDATA[$B$1&"<"]]></formula></cfRule>` +
		`<cfRule type="top10" priority="4" bottom="1" percent="true" rank="5"/></conditionalFormatting>`
	b2 := `<x:conditionalFormatting pivot="1" sqref="B1"><x:cfRule type="aboveAverage" priority="1" aboveAverage="0" stdDev="2" equalAverage="1"/></x:conditionalFormatting>`
	b3 := `<conditionalFormatting sqref="D1"><cfRule type="dataBar" priority="5"><dataBar><cfvo type="min"/><cfvo type="max"/><color rgb="FF638EC6"/></dataBar>` +
		`<extLst><ext uri="{B025F937-C7B1-47D3-B67F-A62EFF666E3E}"><x14:id>{1}</x14:id></ext></extLst></cfRule><extLst/></conditionalFormatting>`
	b4 := `<conditionalFormatting sqref="nope"><cfRule type="containsText" priority="x" text="a &amp; b"/></conditionalFormatting>`
	xml := b1 + "\n<!-- c -->" + b2 + b3 + b4
	blocks, err := ReadConditionalFormats(xml)
	if err != nil {
		t.Fatal(err)
	}
	if len(blocks) != 4 || xml[blocks[0].Start:blocks[0].End] != b1 || xml[blocks[1].Start:blocks[1].End] != b2 || xml[blocks[3].Start:blocks[3].End] != b4 {
		t.Fatalf("blocks %+v", blocks)
	}
	a := blocks[0]
	if !a.AreasOK || !slices.Equal(a.Areas, []Box{{1, 1, 10, 1}, {2, 3, 2, 3}}) || a.Pivot || a.Opaque || len(a.Rules) != 2 {
		t.Errorf("block 1 %+v", a)
	}
	r := a.Rules[0]
	if r.Type != "cellIs" || r.Operator != "between" || !r.HasDxf || r.DxfID != 2 || r.Priority != 3 || !r.StopIfTrue || !r.AboveAverage ||
		!slices.Equal(r.Formulas, []string{"1", `$B$1&"<"`}) || r.Opaque || xml[r.Start:r.End] != `<cfRule type="cellIs" dxfId="2" priority="3" operator="between" stopIfTrue="1"><formula>1</formula><formula><![CDATA[$B$1&"<"]]></formula></cfRule>` {
		t.Errorf("rule 1 %+v", r)
	}
	if r := a.Rules[1]; r.Type != "top10" || !r.Bottom || !r.Percent || !r.HasRank || r.Rank != 5 || r.HasDxf {
		t.Errorf("rule 2 %+v", r)
	}
	if b := blocks[1]; !b.Pivot || len(b.Rules) != 1 || b.Rules[0].AboveAverage || !b.Rules[0].EqualAverage || b.Rules[0].StdDev != 2 {
		t.Errorf("block 2 %+v", b)
	}
	if b := blocks[2]; !b.Opaque || b.Rules[0].Visual != "dataBar" || !b.Rules[0].Opaque {
		t.Errorf("block 3 %+v", b)
	}
	if b := blocks[3]; b.AreasOK || !b.Rules[0].Bad || b.Rules[0].Text != "a & b" {
		t.Errorf("block 4 %+v", b)
	}
	for _, bad := range []string{`<conditionalFormatting>`, `<conditionalFormatting/>`, `<dataValidations/>`, `x<conditionalFormatting sqref="A1"/>`, `<conditionalFormatting sqref="A1"><cfRule priority="1"/></conditionalFormatting>`} {
		if _, err := ReadConditionalFormats(bad); err == nil {
			t.Errorf("%s: no error", bad)
		}
	}
	if blocks, err := ReadConditionalFormats(""); err != nil || len(blocks) != 0 {
		t.Errorf("empty: %v %v", blocks, err)
	}
}

// TestRuleFormula: the formulas Excel stores for the text and blank
// rules (sheet.RuleFormula's doc comment cites the corpus file of each),
// quotes doubled.
func TestRuleFormula(t *testing.T) {
	for _, c := range []struct {
		typ, text string
		row, col  int
		want      string
	}{
		{"containsText", "Grain", 3, 2, `NOT(ISERROR(SEARCH("Grain",B3)))`},
		{"notContainsText", `"ABC"`, 2, 1, `ISERROR(SEARCH("""ABC""",A2))`},
		{"beginsWith", `"ABC"`, 3, 1, `LEFT(A3,LEN("""ABC"""))="""ABC"""`},
		{"endsWith", `"ABC"`, 4, 1, `RIGHT(A4,LEN("""ABC"""))="""ABC"""`},
		{"notContainsBlanks", "", 8, 4, `LEN(TRIM(D8))>0`},
		{"containsBlanks", "", 1, 1, `LEN(TRIM(A1))=0`},
	} {
		if got, ok := RuleFormula(c.typ, c.text, c.row, c.col); !ok || got != c.want {
			t.Errorf("%s %q: %q %v, want %q", c.typ, c.text, got, ok, c.want)
		}
	}
	if _, ok := RuleFormula("cellIs", "", 1, 1); ok {
		t.Error("cellIs has a derived formula")
	}
	if r, c := TopLeft([]Box{{17, 7, 17, 11}, {8, 4, 8, 11}}); r != 8 || c != 4 {
		t.Errorf("TopLeft of G17:K17 D8:K8 is %d,%d, want D8", r, c)
	}
}

// TestShowRule: how each kind of rule shows, and which are read-only
// or not shown.
func TestShowRule(t *testing.T) {
	read := func(xml string) CFRule {
		t.Helper()
		b, err := ReadConditionalFormats(`<conditionalFormatting sqref="B3:B9">` + xml + `</conditionalFormatting>`)
		if err != nil {
			t.Fatal(err)
		}
		return b[0].Rules[0]
	}
	for _, c := range []struct {
		xml, readOnly string
		ok            bool
		want          RuleView
	}{
		{`<cfRule type="cellIs" priority="1" operator="lessThanOrEqual"><formula>$A$1</formula></cfRule>`, "", true,
			RuleView{Type: "cell_is", Priority: 1, Operator: "less_than_or_equal", Formulas: []string{"=$A$1"}}},
		{`<cfRule type="containsText" dxfId="0" priority="2" operator="containsText" text="ab"><formula>NOT(ISERROR(SEARCH("ab",B3)))</formula></cfRule>`, "", true,
			RuleView{Type: "contains_text", Priority: 2, Text: "ab", HasDxf: true}},
		{`<cfRule type="containsText" priority="2" operator="containsText" text="ab"><formula>NOT(ISERROR(SEARCH("ab",B4)))</formula></cfRule>`, "stored formula", true,
			RuleView{Type: "contains_text", Priority: 2, Text: "ab"}},
		{`<cfRule type="aboveAverage" priority="3" aboveAverage="0" stdDev="1"/>`, "", true,
			RuleView{Type: "above_average", Priority: 3, AboveAverage: new(bool), StdDev: ptrInt(1)}},
		{`<cfRule type="iconSet" priority="4" stopIfTrue="1"><iconSet><cfvo type="min"/></iconSet></cfRule>`, "icon_set", true,
			RuleView{Type: "icon_set", Priority: 4, StopIfTrue: true}},
		{`<cfRule type="expression" priority="5"><formula>1</formula><extLst/></cfRule>`, "markup", true,
			RuleView{Type: "expression", Priority: 5, Formulas: []string{"=1"}}},
		{`<cfRule type="fancy" priority="1"/>`, "", false, RuleView{}},
		{`<cfRule type="cellIs" priority="1" operator="about"/>`, "", false, RuleView{}},
		{`<cfRule type="duplicateValues"/>`, "", false, RuleView{}},
	} {
		v, ro, ok := ShowRule(read(c.xml), 3, 2)
		if ok != c.ok || (c.readOnly == "") != (ro == "") || !containsWord(ro, c.readOnly) {
			t.Errorf("%s: ok %v readOnly %q", c.xml, ok, ro)
			continue
		}
		if ok && (!SameRuleView(v, c.want) || v.Priority != c.want.Priority || v.HasDxf != c.want.HasDxf) {
			t.Errorf("%s: %+v, want %+v", c.xml, v, c.want)
		}
	}
}

// ptrInt returns a pointer to n.
func ptrInt(n int) *int { return &n }

// containsWord reports whether s holds word ("" always).
func containsWord(s, word string) bool {
	for i := 0; i+len(word) <= len(s); i++ {
		if s[i:i+len(word)] == word {
			return true
		}
	}
	return false
}

// TestX14ConditionalFormats: the sqrefs and priorities of an extension
// list's x14 conditional formats.
func TestX14ConditionalFormats(t *testing.T) {
	ext := `<extLst><ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}"><x14:conditionalFormattings><x14:conditionalFormatting><x14:cfRule type="dataBar" id="{1}"/><xm:sqref>E2:E17</xm:sqref></x14:conditionalFormatting>` +
		`<x14:conditionalFormatting><x14:cfRule type="iconSet" priority="6" id="{2}"/><xm:sqref>A1 B2</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext>` +
		`<ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}"><x14:dataValidations><x14:dataValidation><xm:sqref>Z1</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst>`
	sq, err := X14ConditionalFormatSqrefs(ext)
	if err != nil || !slices.Equal(sq, []string{"E2:E17", "A1 B2"}) {
		t.Errorf("sqrefs %v %v", sq, err)
	}
	if dv, err := X14ValidationSqrefs(ext); err != nil || !slices.Equal(dv, []string{"Z1"}) {
		t.Errorf("validation sqrefs %v %v", dv, err)
	}
	if ps, err := X14RulePriorities(ext); err != nil || !slices.Equal(ps, []int{6}) {
		t.Errorf("priorities %v %v", ps, err)
	}
}

// FuzzReadConditionalFormats: ReadConditionalFormats, ShowRule,
// X14ConditionalFormatSqrefs and X14RulePriorities never panic, and
// every span ReadConditionalFormats returns is inside its input.
func FuzzReadConditionalFormats(f *testing.F) {
	f.Add(`<conditionalFormatting sqref="A1 B2:C3"><cfRule type="cellIs" dxfId="0" priority="1" operator="between"><formula>1</formula><formula>2</formula></cfRule></conditionalFormatting>`)
	f.Add(`<conditionalFormatting sqref="A1"><cfRule type="containsText" priority="2" operator="containsText" text="a"><formula>NOT(ISERROR(SEARCH("a",A1)))</formula></cfRule><cfRule type="colorScale" priority="3"><colorScale/></cfRule></conditionalFormatting><conditionalFormatting sqref="B1" pivot="1"/>`)
	f.Add(`<extLst><ext><x14:conditionalFormattings><x14:conditionalFormatting><x14:cfRule priority="4"/><xm:sqref>A1</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext></extLst>`)
	f.Fuzz(func(t *testing.T, xml string) {
		if blocks, err := ReadConditionalFormats(xml); err == nil {
			for _, b := range blocks {
				if b.Start < 0 || b.End > len(xml) || b.Start >= b.End {
					t.Fatalf("block span %d..%d of %d", b.Start, b.End, len(xml))
				}
				row, col := TopLeft(b.Areas)
				for _, r := range b.Rules {
					if r.Start < b.Start || r.End > b.End || r.Start >= r.End {
						t.Fatalf("rule span %d..%d outside %d..%d", r.Start, r.End, b.Start, b.End)
					}
					ShowRule(r, row, col)
				}
			}
		}
		if _, err := X14ConditionalFormatSqrefs(xml); err != nil {
			return // only a panic fails
		}
		if _, err := X14RulePriorities(xml); err != nil {
			return
		}
	})
}
