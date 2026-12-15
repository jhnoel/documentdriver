package apply

import (
	"bytes"
	"errors"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/soffice"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Conditional formatting: read shows it in conditional_formats,
// range.set_conditional_format and range.delete_conditional_format
// write it, and the write takes back what read shows.

// cfX14 is an Excel 2010 extension list holding one x14 data bar on
// Other!B1:B5 (the form of apache-poi's
// NewStyleConditionalFormattings.xlsx in the corpus).
const cfX14 = `<extLst><ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
	`<x14:conditionalFormattings><x14:conditionalFormatting xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:cfRule type="dataBar" priority="9" id="{9B4F274F-F774-40EE-9C50-A8B810847010}">` +
	`<x14:dataBar minLength="0" maxLength="100"><x14:cfvo type="autoMin"/><x14:cfvo type="autoMax"/></x14:dataBar></x14:cfRule><xm:sqref>B1:B5</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext></extLst>`

// The dxfs of cfBook: Excel's "light red fill with dark red text"
// (apache-poi NewStyleConditionalFormattings.xlsx), a bold, not italic,
// thin-bordered format (apache-poi ConditionalFormattingSamples.xlsx,
// dxf 61), and a yellow fill with a font size and a theme colour read
// cannot show.
var cfDxfs = []string{
	`<dxf><font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill></dxf>`,
	`<dxf><font><b/><i val="0"/></font><border><left style="thin"><color auto="1"/></left><right style="thin"><color auto="1"/></right><top style="thin"><color auto="1"/></top><bottom style="thin"><color auto="1"/></bottom></border></dxf>`,
	`<dxf><font><sz val="9"/><color theme="1"/></font><fill><patternFill><bgColor rgb="FFFFEB9C"/></patternFill></fill></dxf>`,
}

// cfBook is the conditional formatting workbook. Budget holds two
// cellIs rules on B2:B10, an expression rule over two areas, a text
// rule as Excel stores it, a top10 and an aboveAverage rule on F1:F20,
// a duplicate rule on G1:G5 and a color scale (read-only) on H2:H10.
// Other holds a unique rule on A1:A5 and an x14 data bar on B1:B5.
func cfBook() xlsxtest.Book {
	return xlsxtest.Book{
		Dxfs: cfDxfs,
		Sheets: []xlsxtest.Sheet{
			{Name: "Budget", Dimension: "A1:H3",
				Rows: `<row r="1"><c r="A1" t="inlineStr"><is><t>Item</t></is></c><c r="H1"><v>50</v></c></row><row r="2"><c r="B2"><v>120</v></c></row>`,
				Tail: `<conditionalFormatting sqref="B2:B10"><cfRule type="cellIs" dxfId="0" priority="2" operator="greaterThan"><formula>100</formula></cfRule>` +
					`<cfRule type="cellIs" dxfId="1" priority="3" operator="between"><formula>10</formula><formula>$H$1</formula></cfRule></conditionalFormatting>` +
					`<conditionalFormatting sqref="C2:C10 E2"><cfRule type="expression" dxfId="2" priority="1" stopIfTrue="1"><formula>MOD(ROW(C2),2)=0</formula></cfRule></conditionalFormatting>` +
					`<conditionalFormatting sqref="D2:D10"><cfRule type="containsText" dxfId="0" priority="4" operator="containsText" text="Grain"><formula>NOT(ISERROR(SEARCH("Grain",D2)))</formula></cfRule></conditionalFormatting>` +
					`<conditionalFormatting sqref="F1:F20"><cfRule type="top10" dxfId="1" priority="5" bottom="1" rank="3"/><cfRule type="aboveAverage" dxfId="2" priority="6" aboveAverage="0" stdDev="1"/></conditionalFormatting>` +
					`<conditionalFormatting sqref="G1:G5"><cfRule type="duplicateValues" dxfId="0" priority="7"/></conditionalFormatting>` +
					`<conditionalFormatting sqref="H2:H10"><cfRule type="colorScale" priority="8"><colorScale><cfvo type="min"/><cfvo type="max"/><color rgb="FFF8696B"/><color rgb="FF63BE7B"/></colorScale></cfRule></conditionalFormatting>`},
			{Name: "Other", Dimension: "A1", Rows: `<row r="1"><c r="A1"><v>5</v></c></row>`,
				Tail: `<conditionalFormatting sqref="A1:A5"><cfRule type="uniqueValues" dxfId="2" priority="1"/></conditionalFormatting>`,
				End:  cfX14},
		}}
}

// The read forms of cfBook's conditional formats.
const (
	cfDxf0 = `"dxf":{"color":"9C0006","fill":"FFC7CE"}`
	cfDxf1 = `"dxf":{"bold":true,"italic":false,"border":"thin"}`
	cfDxf2 = `"dxf":{"fill":"FFEB9C"}`
	cfB    = `{"at":"Budget!B2:B10","rules":[{"type":"cell_is","priority":2,"operator":"greater_than","formulas":["=100"],` + cfDxf0 + `},{"type":"cell_is","priority":3,"operator":"between","formulas":["=10","=$H$1"],` + cfDxf1 + `}]}`
	cfC    = `{"at":"Budget!C2:C10 E2","rules":[{"type":"expression","priority":1,"formulas":["=MOD(ROW(C2),2)=0"],` + cfDxf2 + `,"stop_if_true":true}]}`
	cfD    = `{"at":"Budget!D2:D10","rules":[{"type":"contains_text","priority":4,"text":"Grain",` + cfDxf0 + `}]}`
	cfF    = `{"at":"Budget!F1:F20","rules":[{"type":"top10","priority":5,"rank":3,"bottom":true,` + cfDxf1 + `},{"type":"above_average","priority":6,"above_average":false,"std_dev":1,` + cfDxf2 + `}]}`
	cfG    = `{"at":"Budget!G1:G5","rules":[{"type":"duplicate_values","priority":7,` + cfDxf0 + `}]}`
	cfH    = `{"at":"Budget!H2:H10","rules":[{"type":"color_scale","priority":8}]}`
	cfO    = `{"at":"Other!A1:A5","rules":[{"type":"unique_values","priority":1,` + cfDxf2 + `}]}`
)

// condFormatsOf is read --range rng's conditional_formats, as JSON.
func condFormatsOf(t *testing.T, data []byte, rng string) string {
	t.Helper()
	c, err := read.Cells(data, read.CellsRequest{Range: rng}, read.Options{})
	if err != nil {
		return "error: " + err.Error()
	}
	b, err := cli.Marshal(c.ConditionalFormats)
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// TestCondFormatsRead: read lists every conditional format with a cell
// in the range, at its whole sqref, in document order, its dxfs in
// range.format's fields; the read-only color scale with a note; what a
// dxf holds that its fields cannot show, and the x14 data bar, noted;
// --sheet lists them all, used range or not.
func TestCondFormatsRead(t *testing.T) {
	_, data := hlWrite(t, cfBook())
	all := "[" + cfB + "," + cfC + "," + cfD + "," + cfF + "," + cfG + "," + cfH + "]"
	for rng, want := range map[string]string{
		"Budget!A1:H20":  all,
		"Budget!E2":      "[" + cfC + "]",
		"Budget!B10:C10": "[" + cfB + "," + cfC + "]",
		"Budget!F20":     "[" + cfF + "]",
		"Budget!I1:Z9":   `[]`,
		"Other!A1:C5":    "[" + cfO + "]",
	} {
		if got := condFormatsOf(t, data, rng); got != want {
			t.Errorf("%s:\n got %s\nwant %s", rng, got, want)
		}
	}
	c, err := read.Cells(data, read.CellsRequest{Sheet: "sheet:Budget"}, read.Options{})
	if err != nil || len(c.ConditionalFormats) != 6 {
		t.Fatalf("--sheet: %v %+v", err, c)
	}
	if !hasNote(c.Notes, "Budget!H2:H10", "color_scale") || !hasNote(c.Notes, "Budget!C2:C10 E2", "font property") || !hasNote(c.Notes, "Budget!C2:C10 E2", "theme") {
		t.Errorf("notes %+v", c.Notes)
	}
	// Other's used range is A1: its rule on A1:A5 is still listed, and
	// the x14 data bar is noted.
	o, err := read.Cells(data, read.CellsRequest{Sheet: "sheet:Other"}, read.Options{})
	if err != nil || len(o.ConditionalFormats) != 1 || !hasNote(o.Notes, "Other!B1:B5", "x14") {
		t.Errorf("--sheet Other: %v %+v %+v", err, o.ConditionalFormats, o.Notes)
	}
}

type cfCase struct {
	name string
	book func() xlsxtest.Book
	plan *ops.Plan
	// rng and want are read --range rng's conditional formats after the
	// plan; part are substrings the sheet part (sheet, default 1) must
	// hold, nopart those it must not; styles substrings of the styles
	// part.
	rng, want            string
	sheet                int
	part, nopart, styles []string
}

// cfRule is a CondRule for the cases.
type cfRule = ops.CondRule

// cfCases are the writing cases of TestCondFormatsWrite. Their expected
// rows are derived from cfBook by hand: the blocks a target holds whole
// are replaced or removed, the rest kept byte for byte; new priorities
// follow the sheet's largest (8 on Budget, 9 on Other with its x14
// rule); a new dxf is appended after cfDxfs (dxfId 3) unless its bytes
// are an entry's.
func cfCases() []cfCase {
	all := "Budget!A1:Z30"
	red := &ops.CondDxf{Color: ops.Ptr("9C0006"), Fill: ops.Ptr("FFC7CE")}
	return []cfCase{
		{name: "a new cell_is block with a new dxf",
			plan: ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!J1:J10"), Rules: []cfRule{{Type: "cell_is", Operator: ops.Ptr("less_than"), Formulas: []string{"=0"}, Dxf: &ops.CondDxf{Fill: ops.Ptr("00ff00"), Bold: ops.Ptr(true)}}}}),
			rng:  all, want: "[" + cfB + "," + cfC + "," + cfD + "," + cfF + "," + cfG + "," + cfH + `,{"at":"Budget!J1:J10","rules":[{"type":"cell_is","priority":9,"operator":"less_than","formulas":["=0"],"dxf":{"bold":true,"fill":"00FF00"}}]}]`,
			part:   []string{`</cfRule></conditionalFormatting><conditionalFormatting sqref="J1:J10"><cfRule type="cellIs" dxfId="3" priority="9" operator="lessThan"><formula>0</formula></cfRule></conditionalFormatting>`},
			styles: []string{`<dxfs count="4">`, `<dxf><font><b/></font><fill><patternFill><bgColor rgb="FF00FF00"/></patternFill></fill></dxf></dxfs>`}},
		{name: "changing one rule keeps the other's bytes, its priority and its stored formula",
			plan: ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!B2:B10"), Rules: []cfRule{
				{Type: "cell_is", Priority: ops.Ptr(2), Operator: ops.Ptr("greater_than"), Formulas: []string{"=100"}, Dxf: red},
				{Type: "cell_is", Operator: ops.Ptr("between"), Formulas: []string{"=10", "=$H$1"}, Dxf: red}}}),
			rng: "Budget!B2", want: `[{"at":"Budget!B2:B10","rules":[{"type":"cell_is","priority":2,"operator":"greater_than","formulas":["=100"],` + cfDxf0 + `},{"type":"cell_is","priority":3,"operator":"between","formulas":["=10","=$H$1"],` + cfDxf0 + `}]}]`,
			part:   []string{`<conditionalFormatting sqref="B2:B10"><cfRule type="cellIs" dxfId="0" priority="2" operator="greaterThan"><formula>100</formula></cfRule><cfRule type="cellIs" dxfId="0" priority="3" operator="between"><formula>10</formula><formula>$H$1</formula></cfRule></conditionalFormatting><conditionalFormatting sqref="C2:C10 E2">`},
			styles: []string{`<dxfs count="3">`}},
		{name: "an area replaces the blocks inside it with a text rule relative to its top-left cell",
			plan: ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!C1:E10"), Rules: []cfRule{{Type: "begins_with", Text: ops.Ptr(`a"b`), Dxf: red, StopIfTrue: ops.Ptr(true)}}}),
			rng:  all, want: "[" + cfB + `,{"at":"Budget!C1:E10","rules":[{"type":"begins_with","priority":9,"text":"a\"b",` + cfDxf0 + `,"stop_if_true":true}]},` + cfF + "," + cfG + "," + cfH + "]",
			part:   []string{`<conditionalFormatting sqref="C1:E10"><cfRule type="beginsWith" dxfId="0" priority="9" stopIfTrue="1" operator="beginsWith" text="a&quot;b"><formula>LEFT(C1,LEN("a""b"))="a""b"</formula></cfRule></conditionalFormatting><conditionalFormatting sqref="F1:F20">`},
			nopart: []string{`sqref="D2:D10"`, `MOD(ROW`}},
		{name: "every writable type, explicit priorities",
			plan: ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!K2:K9 M1"), Rules: []cfRule{
				{Type: "not_contains_text", Priority: ops.Ptr(20), Text: ops.Ptr("x"), Dxf: red},
				{Type: "ends_with", Priority: ops.Ptr(21), Text: ops.Ptr("z")},
				{Type: "contains_blanks", Priority: ops.Ptr(22), Dxf: &ops.CondDxf{Border: ops.Ptr("dashed"), BorderColor: ops.Ptr("112233")}},
				{Type: "not_contains_blanks", Priority: ops.Ptr(23), Dxf: &ops.CondDxf{Underline: ops.Ptr(false), Italic: ops.Ptr(true)}},
				{Type: "top10", Priority: ops.Ptr(24), Rank: ops.Ptr(10), Percent: ops.Ptr(true)},
				{Type: "above_average", Priority: ops.Ptr(25), EqualAverage: ops.Ptr(true), AboveAverage: ops.Ptr(true)},
				{Type: "unique_values", Priority: ops.Ptr(26)},
				{Type: "expression", Priority: ops.Ptr(27), Formulas: []string{"=AND(K2>1,$M$1)"}},
				{Type: "cell_is", Priority: ops.Ptr(28), Operator: ops.Ptr("not_between"), Formulas: []string{"=1", "=SUM(K2:K3)"}}}}),
			rng: "Budget!M1", want: `[{"at":"Budget!K2:K9 M1","rules":[{"type":"not_contains_text","priority":20,"text":"x",` + cfDxf0 + `},{"type":"ends_with","priority":21,"text":"z"},` +
				`{"type":"contains_blanks","priority":22,"dxf":{"border":"dashed","border_color":"112233"}},{"type":"not_contains_blanks","priority":23,"dxf":{"italic":true,"underline":false}},` +
				`{"type":"top10","priority":24,"rank":10,"percent":true},{"type":"above_average","priority":25,"equal_average":true},{"type":"unique_values","priority":26},` +
				`{"type":"expression","priority":27,"formulas":["=AND(K2>1,$M$1)"]},{"type":"cell_is","priority":28,"operator":"not_between","formulas":["=1","=SUM(K2:K3)"]}]}]`,
			part: []string{`<cfRule type="notContainsText" dxfId="0" priority="20" operator="notContains" text="x"><formula>ISERROR(SEARCH("x",K1))</formula></cfRule>`,
				`<cfRule type="endsWith" priority="21" operator="endsWith" text="z"><formula>RIGHT(K1,LEN("z"))="z"</formula></cfRule>`,
				`<cfRule type="containsBlanks" dxfId="3" priority="22"><formula>LEN(TRIM(K1))=0</formula></cfRule>`,
				`<cfRule type="notContainsBlanks" dxfId="4" priority="23"><formula>LEN(TRIM(K1))&gt;0</formula></cfRule>`,
				`<cfRule type="top10" priority="24" percent="1" rank="10"/>`, `<cfRule type="aboveAverage" priority="25" equalAverage="1"/>`, `<cfRule type="uniqueValues" priority="26"/>`},
			styles: []string{`<dxf><border><left style="dashed"><color rgb="FF112233"/></left><right style="dashed"><color rgb="FF112233"/></right><top style="dashed"><color rgb="FF112233"/></top><bottom style="dashed"><color rgb="FF112233"/></bottom></border></dxf>`,
				`<dxf><font><i/><u val="none"/></font></dxf>`}},
		{name: "delete one", plan: ops.NewPlan(&ops.RangeDeleteConditionalFormat{At: ops.AtSqref("Budget!G1:G5")}),
			rng: all, want: "[" + cfB + "," + cfC + "," + cfD + "," + cfF + "," + cfH + "]", nopart: []string{`duplicateValues`}},
		{name: "delete several areas, the read-only color scale too", plan: ops.NewPlan(&ops.RangeDeleteConditionalFormat{At: ops.AtSqref("Budget!C1:E20 H1:H10")}),
			rng: all, want: "[" + cfB + "," + cfF + "," + cfG + "]", nopart: []string{`colorScale`, `expression`}},
		{name: "delete all removes every element", plan: ops.NewPlan(&ops.RangeDeleteConditionalFormat{At: ops.AtSqref(all)}),
			rng: all, want: `[]`, nopart: []string{`conditionalFormatting`}, styles: []string{`<dxfs count="3">`}},
		{name: "row.insert moves a block the plan wrote", plan: ops.NewPlan(
			&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!J1"), Rules: []cfRule{{Type: "expression", Formulas: []string{"=J1>$H$1"}}}},
			&ops.RowInsert{At: ops.AtRows("Budget!1:1"), Position: ops.Before}),
			rng: "Budget!J1:J5", want: `[{"at":"Budget!J2","rules":[{"type":"expression","priority":9,"formulas":["=J2>$H$2"]}]}]`},
		{name: "column.delete then a block over the moved one", plan: ops.NewPlan(
			&ops.ColumnDelete{At: ops.AtCols("Budget!A:A")},
			&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!C2:C10"), Rules: []cfRule{{Type: "contains_text", Text: ops.Ptr("Grain"), Dxf: red}}}),
			rng: "Budget!C2", want: `[{"at":"Budget!C2:C10","rules":[{"type":"contains_text","priority":4,"text":"Grain",` + cfDxf0 + `}]}]`,
			part: []string{`<conditionalFormatting sqref="C2:C10"><cfRule type="containsText" dxfId="0" priority="4" operator="containsText" text="Grain"><formula>NOT(ISERROR(SEARCH("Grain",C2)))</formula></cfRule></conditionalFormatting>`}},
		{name: "a sheet with an x14 data bar elsewhere", sheet: 2,
			plan: ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Other!C1:C2"), Rules: []cfRule{{Type: "duplicate_values", Dxf: red}}}),
			rng:  "Other!A1:C5", want: "[" + cfO + `,{"at":"Other!C1:C2","rules":[{"type":"duplicate_values","priority":10,` + cfDxf0 + `}]}]`},
		{name: "a workbook with an empty dxfs gets its first entry", book: func() xlsxtest.Book { b := withoutDxfIDs(cfBook()); b.Dxfs = nil; return b },
			plan: ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!J1"), Rules: []cfRule{{Type: "duplicate_values", Dxf: red}}}),
			rng:  "Budget!J1", want: `[{"at":"Budget!J1","rules":[{"type":"duplicate_values","priority":9,` + cfDxf0 + `}]}]`,
			styles: []string{`<dxfs count="1"><dxf><font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill></dxf></dxfs>`}},
	}
}

// TestCondFormatsWrite: each writing case through Run with the real
// gate: read after write, the sheet and styles parts, untouched parts
// byte for byte, no stale-values, atomicity under injected save faults,
// determinism.
func TestCondFormatsWrite(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, c := range cfCases() {
			t.Run(c.name, func(t *testing.T) {
				book := cfBook
				if c.book != nil {
					book = c.book
				}
				in, before := hlWrite(t, book())
				out := filepath.Join(t.TempDir(), "out.xlsx")
				res, err := Run(in, c.plan, Options{Out: out})
				if err != nil {
					t.Fatal(err)
				}
				written, err := os.ReadFile(out) //nolint:gosec // test output
				if err != nil {
					t.Fatal(err)
				}
				if got := condFormatsOf(t, written, c.rng); got != c.want {
					t.Errorf("conditional formats:\n got %s\nwant %s", got, c.want)
				}
				name := "xl/worksheets/sheet1.xml"
				if c.sheet == 2 {
					name = "xl/worksheets/sheet2.xml"
				}
				part := partOf(t, written, name)
				for _, s := range c.part {
					if !strings.Contains(part, s) {
						t.Errorf("sheet lacks %s:\n%s", s, part)
					}
				}
				for _, s := range c.nopart {
					if strings.Contains(part, s) {
						t.Errorf("sheet keeps %s", s)
					}
				}
				styles := partOf(t, written, "xl/styles.xml")
				for _, s := range c.styles {
					if !strings.Contains(styles, s) {
						t.Errorf("styles lack %s:\n%s", s, styles)
					}
				}
				checkUntouched(t, before, written, res.Parts)
				checkUnitsRoundTrip(t, written, res)
				for _, h := range res.Hazards {
					if h.Kind == "stale-values" && !strings.Contains(c.name, "row.insert") && !strings.Contains(c.name, "column.delete") {
						t.Errorf("a conditional format write reported stale-values")
					}
				}
				again := filepath.Join(t.TempDir(), "again.xlsx")
				if _, err := Run(in, c.plan, Options{Out: again}); err != nil {
					t.Fatal(err)
				}
				if b, _ := os.ReadFile(again); !bytes.Equal(b, written) { //nolint:gosec // test output
					t.Error("a second run wrote different bytes")
				}
				checkAtomic(t, in, before, c.plan)
			})
		}
	})
}

// TestCondFormatsNoStylesPart: a rule with a dxf on a workbook without
// a styles part adds one, with the dxf as its only dxfs entry (its
// other rules name no entry: ruling C13).
func TestCondFormatsNoStylesPart(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := withoutDxfIDs(cfBook())
		b.NoStyles = true
		in, _ := hlWrite(t, b)
		out := filepath.Join(t.TempDir(), "out.xlsx")
		p := ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!J1"), Rules: []cfRule{{Type: "unique_values", Dxf: &ops.CondDxf{Bold: ops.Ptr(true)}}}})
		if _, err := Run(in, p, Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if got, want := condFormatsOf(t, written, "Budget!J1"), `[{"at":"Budget!J1","rules":[{"type":"unique_values","priority":9,"dxf":{"bold":true}}]}]`; got != want {
			t.Errorf("got %s, want %s", got, want)
		}
		if s := partOf(t, written, "xl/styles.xml"); !strings.Contains(s, `<dxfs count="1"><dxf><font><b/></font></dxf></dxfs>`) {
			t.Errorf("styles: %s", s)
		}
	})
}

// sendBackCondFormat is the range.set_conditional_format that writes e
// as read shows it.
func sendBackCondFormat(e read.CondFormatEntry) *ops.RangeSetConditionalFormat {
	o := &ops.RangeSetConditionalFormat{At: ops.AtSqref(e.At)}
	opt := func(s string) *string {
		if s == "" {
			return nil
		}
		return ops.Ptr(s)
	}
	flag := func(v bool) *bool {
		if !v {
			return nil
		}
		return ops.Ptr(true)
	}
	for _, r := range e.Rules {
		c := ops.CondRule{Type: r.Type, Priority: ops.Ptr(r.Priority), Operator: opt(r.Operator), Formulas: r.Formulas, Text: opt(r.Text),
			Rank: r.Rank, Percent: flag(r.Percent), Bottom: flag(r.Bottom), AboveAverage: r.AboveAverage, EqualAverage: flag(r.EqualAverage),
			StdDev: r.StdDev, StopIfTrue: flag(r.StopIfTrue)}
		if r.Dxf != nil {
			c.Dxf = &ops.CondDxf{Bold: r.Dxf.Bold, Italic: r.Dxf.Italic, Underline: r.Dxf.Underline, Color: r.Dxf.Color, Fill: r.Dxf.Fill, Border: r.Dxf.Border, BorderColor: r.Dxf.BorderColor}
		}
		o.Rules = append(o.Rules, c)
	}
	return o
}

// TestCondFormatsIdentity: every conditional format read shows that a
// plan can write (all but the color scale), sent back as
// range.set_conditional_format (through its JSON, as an agent sends
// it), and a delete over cells without conditional formats, write
// nothing.
func TestCondFormatsIdentity(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, before := hlWrite(t, cfBook())
		var plan strings.Builder
		plan.WriteString(`{"ops":[`)
		n := 0
		for _, rng := range []string{"Budget!A1:G20", "Other!A1:H20"} {
			c, err := read.Cells(before, read.CellsRequest{Range: rng}, read.Options{})
			if err != nil {
				t.Fatal(err)
			}
			for _, e := range c.ConditionalFormats {
				b, err := cli.Marshal(e)
				if err != nil {
					t.Fatal(err)
				}
				plan.WriteString(`{"op":"range.set_conditional_format",` + string(b[1:]) + ",")
				n++
			}
		}
		plan.WriteString(`{"op":"range.delete_conditional_format","at":"Budget!I1:Z9 A20"},{"op":"range.delete_conditional_format","at":"Other!C1:D3"},` +
			// A block set and deleted in one plan leaves nothing.
			`{"op":"range.set_conditional_format","at":"Budget!J1","rules":[{"type":"unique_values"}]},{"op":"range.delete_conditional_format","at":"Budget!J1"}]}`)
		p, errs := ops.ParsePlan([]byte(plan.String()))
		if len(errs) > 0 {
			t.Fatalf("%v\n%s", errs, plan.String())
		}
		if n != 6 || len(p.Ops) != 10 {
			t.Fatalf("%d blocks, %d ops", n, len(p.Ops))
		}
		out := filepath.Join(t.TempDir(), "out.xlsx")
		res, err := Run(in, p, Options{Out: out})
		if err != nil {
			t.Fatal(err)
		}
		if res.Saved != "" || len(res.Parts) != 0 || len(res.Changed) != 0 {
			t.Errorf("identity write: saved %q parts %v changed %s", res.Saved, res.Parts, res.Changed)
		}
		if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
			t.Error("an identity write wrote a file")
		}
	})
}

// TestCondFormatsRefused: what the ops refuse, with the code and path.
func TestCondFormatsRefused(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, cfBook())
		odd := cfBook()
		odd.Sheets[1].Tail = `<conditionalFormatting pivot="1" sqref="D1:D3"><cfRule type="cellIs" dxfId="0" priority="2" operator="greaterThan"><formula>10</formula></cfRule></conditionalFormatting>` +
			`<conditionalFormatting sqref="E1"><cfRule type="cellIs" dxfId="0" priority="3" operator="equal"><formula>1</formula></cfRule><extLst><ext uri="{X}"/></extLst></conditionalFormatting>` +
			`<conditionalFormatting sqref="F1"><cfRule type="dataBar" priority="4"><dataBar><cfvo type="min"/><cfvo type="max"/><color rgb="FF638EC6"/></dataBar><extLst><ext uri="{B025F937-C7B1-47D3-B67F-A62EFF666E3E}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><x14:id>{1}</x14:id></ext></extLst></cfRule></conditionalFormatting>`
		odd.Sheets[1].End = ""
		oddIn, _ := hlWrite(t, odd)
		set := func(at, rules string) string {
			return `{"ops":[{"op":"range.set_conditional_format","at":"` + at + `","rules":` + rules + `}]}`
		}
		for _, c := range []struct {
			name, in, plan, code, path string
		}{
			{"cuts a block", in, set("Budget!B2:B5", `[{"type":"unique_values"}]`), cli.CodeOperationFailed, "ops[0].at"},
			{"delete cuts a block", in, `{"ops":[{"op":"range.delete_conditional_format","at":"Budget!C2:C10"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"x14 set", in, set("Other!B2", `[{"type":"unique_values"}]`), cli.CodeOperationFailed, "ops[0].at"},
			{"x14 delete", in, `{"ops":[{"op":"range.delete_conditional_format","at":"Other!A1:C5"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"replace a read-only color scale", in, set("Budget!H1:H10", `[{"type":"unique_values"}]`), cli.CodeOperationFailed, "ops[0].at"},
			{"a priority another rule has", in, set("Budget!J1", `[{"type":"unique_values","priority":2}]`), cli.CodeOperationFailed, "ops[0].rules[0].priority"},
			{"pivot set", oddIn, set("Other!D1:D3", `[{"type":"unique_values"}]`), cli.CodeOperationFailed, "ops[0].at"},
			{"pivot delete", oddIn, `{"ops":[{"op":"range.delete_conditional_format","at":"Other!D1:D5"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"replace a block with unmodeled markup", oddIn, set("Other!E1", `[{"type":"unique_values"}]`), cli.CodeOperationFailed, "ops[0].at"},
			{"replace a rule linked to an x14 one", oddIn, set("Other!F1", `[{"type":"unique_values"}]`), cli.CodeOperationFailed, "ops[0].at"},
			{"no rules", in, set("Budget!J1", `[]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"read-only type", in, set("Budget!J1", `[{"type":"color_scale"}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"stored type name", in, set("Budget!J1", `[{"type":"cellIs","operator":"equal","formulas":["=1"]}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"cell_is without operator", in, set("Budget!J1", `[{"type":"cell_is","formulas":["=1"]}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"text operator on cell_is", in, set("Budget!J1", `[{"type":"cell_is","operator":"begins_with","formulas":["=1"]}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"operator on expression", in, set("Budget!J1", `[{"type":"expression","operator":"equal","formulas":["=1"]}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"between with one formula", in, set("Budget!J1", `[{"type":"cell_is","operator":"between","formulas":["=1"]}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"formulas on top10", in, set("Budget!J1", `[{"type":"top10","rank":1,"formulas":["=1"]}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"formula without =", in, set("Budget!J1", `[{"type":"expression","formulas":["A1>0"]}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"bad formula", in, set("Budget!J1", `[{"type":"expression","formulas":["=(1"]}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"text missing", in, set("Budget!J1", `[{"type":"ends_with"}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"text with a control character", in, set("Budget!J1", `[{"type":"contains_text","text":"a\u0001"}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"text on a blank rule", in, set("Budget!J1", `[{"type":"contains_blanks","text":"a"}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"rank missing", in, set("Budget!J1", `[{"type":"top10"}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"percent rank past 100", in, set("Budget!J1", `[{"type":"top10","rank":101,"percent":true}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"std_dev 4", in, set("Budget!J1", `[{"type":"above_average","std_dev":4}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"bottom on above_average", in, set("Budget!J1", `[{"type":"above_average","bottom":true}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"priority 0", in, set("Budget!J1", `[{"type":"unique_values","priority":0}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"a priority twice", in, set("Budget!J1", `[{"type":"unique_values","priority":30},{"type":"duplicate_values","priority":30}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"empty dxf", in, set("Budget!J1", `[{"type":"unique_values","dxf":{}}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"dxf colour", in, set("Budget!J1", `[{"type":"unique_values","dxf":{"color":"#FF0000"}}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"dxf border none", in, set("Budget!J1", `[{"type":"unique_values","dxf":{"border":"none"}}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"dxf border_color alone", in, set("Budget!J1", `[{"type":"unique_values","dxf":{"bold":true,"border_color":"FF0000"}}]`), cli.CodeInvalidOperation, "ops[0].rules"},
			{"dxf number format", in, set("Budget!J1", `[{"type":"unique_values","dxf":{"number_format":"0%"}}]`), cli.CodeInvalidPlan, "ops[0].rules[0].dxf.number_format"},
			{"overlapping areas", in, `{"ops":[{"op":"range.delete_conditional_format","at":"Budget!A1:B2 B2"}]}`, cli.CodeInvalidOperation, "ops[0].at"},
			{"no such sheet", in, set("Gone!A1", `[{"type":"unique_values"}]`), cli.CodeNotFound, "ops[0].at"},
		} {
			t.Run(c.name, func(t *testing.T) {
				p, errs := ops.ParsePlan([]byte(c.plan))
				var err error
				if len(errs) > 0 {
					err = errs
				} else {
					_, err = Run(c.in, p, Options{DryRun: true})
				}
				code, path := errCodePath(err)
				if code != c.code || path != c.path {
					t.Errorf("got %s at %s (%v), want %s at %s", code, path, err, c.code, c.path)
				}
			})
		}
		// The block with unmodeled markup and the rule linked to an x14
		// one can be deleted; read leaves the first out and shows the
		// second as read-only, each with a note.
		_, data := hlWrite(t, odd)
		c, err := read.Cells(data, read.CellsRequest{Range: "Other!A1:F5"}, read.Options{})
		if err != nil || condFormatsOf(t, data, "Other!A1:F5") != `[{"at":"Other!F1","rules":[{"type":"data_bar","priority":4}]}]` ||
			!hasNote(c.Notes, "Other!E1", "does not model") || !hasNote(c.Notes, "Other!D1:D3", "pivot") || !hasNote(c.Notes, "Other!F1", "read-only") {
			t.Errorf("odd read: %v %s %+v", err, condFormatsOf(t, data, "Other!A1:F5"), c.Notes)
		}
		out := filepath.Join(t.TempDir(), "out.xlsx")
		if _, err := Run(oddIn, ops.NewPlan(&ops.RangeDeleteConditionalFormat{At: ops.AtSqref("Other!E1:F1")}), Options{Out: out}); err != nil {
			t.Fatalf("delete unmodeled: %v", err)
		}
	})
}

// TestCondFormatsKeepStoredFormula: a stored formula Store would write
// differently (a future function without its _xlfn. prefix) is shown
// as stored, sent back as a no-op, and kept as stored when the rule's
// dxf changes; a new formula is stored with the prefix.
func TestCondFormatsKeepStoredFormula(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := cfBook()
		b.Sheets[1].Tail = `<conditionalFormatting sqref="D1"><cfRule type="expression" priority="3"><formula>concat(A1,"x")="ax"</formula></cfRule></conditionalFormatting>`
		in, before := hlWrite(t, b)
		want := `[{"at":"Other!D1","rules":[{"type":"expression","priority":3,"formulas":["=concat(A1,\"x\")=\"ax\""]}]}]`
		if got := condFormatsOf(t, before, "Other!D1"); got != want {
			t.Fatalf("read %s, want %s", got, want)
		}
		f := []string{`=concat(A1,"x")="ax"`}
		same := ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Other!D1"), Rules: []cfRule{{Type: "expression", Formulas: f}}})
		res, err := Run(in, same, Options{DryRun: true})
		if err != nil || len(res.Parts) != 0 {
			t.Fatalf("send back: %v, parts %v", err, res.Parts)
		}
		out := filepath.Join(t.TempDir(), "out.xlsx")
		changed := ops.NewPlan(
			&ops.RangeSetConditionalFormat{At: ops.AtSqref("Other!D1"), Rules: []cfRule{{Type: "expression", Formulas: f, Dxf: &ops.CondDxf{Bold: ops.Ptr(true)}}}},
			&ops.RangeSetConditionalFormat{At: ops.AtSqref("Other!E1"), Rules: []cfRule{{Type: "expression", Formulas: f}}})
		if _, err := Run(in, changed, Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		part := partOf(t, written, "xl/worksheets/sheet2.xml")
		for _, s := range []string{`<cfRule type="expression" dxfId="3" priority="3"><formula>concat(A1,"x")="ax"</formula>`, `<conditionalFormatting sqref="E1"><cfRule type="expression" priority="10"><formula>_xlfn.concat(A1,"x")="ax"</formula>`} {
			if !strings.Contains(part, s) {
				t.Errorf("sheet lacks %s:\n%s", s, part)
			}
		}
	})
}

// TestCondFormatsLibreOffice: LibreOffice, converting a written
// workbook to xlsx again (a render check, not a validity check: no
// Office app is run), keeps the rules the plan wrote and kept, with
// their formats, and drops the block it deleted. Needs DD_SOFFICE or
// soffice.
func TestCondFormatsLibreOffice(t *testing.T) {
	bin := soffice.Find(os.Getenv("DD_SOFFICE"), "soffice", soffice.DefaultPaths...)
	if bin == "" {
		t.Skip("no LibreOffice (set DD_SOFFICE)")
	}
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, cfBook())
		dir := t.TempDir()
		out := filepath.Join(dir, "written.xlsx")
		p := ops.NewPlan(
			&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!J1:J10"), Rules: []cfRule{
				{Type: "cell_is", Operator: ops.Ptr("greater_than"), Formulas: []string{"=5"}, Dxf: &ops.CondDxf{Bold: ops.Ptr(true), Fill: ops.Ptr("00FF00")}},
				{Type: "contains_text", Text: ops.Ptr("ab"), Dxf: &ops.CondDxf{Color: ops.Ptr("0000FF")}}}},
			&ops.RangeDeleteConditionalFormat{At: ops.AtSqref("Budget!G1:G5")})
		if _, err := Run(in, p, Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		profile := (&url.URL{Scheme: "file", Path: filepath.ToSlash(filepath.Join(dir, "profile"))}).String()
		conv := filepath.Join(dir, "conv")
		if b, err := soffice.Run(soffice.Within(t, 2*time.Minute), "", bin, "-env:UserInstallation="+profile, "--headless", "--norestore", "--nologo",
			"--nodefault", "--nolockcheck", "--convert-to", "xlsx", "--outdir", conv, out); err != nil {
			t.Fatalf("soffice: %v: %s", err, b)
		}
		data, err := os.ReadFile(filepath.Join(conv, "written.xlsx")) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		got := condFormatsOf(t, data, "Budget!A1:J20")
		t.Logf("LibreOffice's conditional formats: %s", got)
		for _, want := range []string{`"type":"cell_is"`, `"operator":"greater_than","formulas":["=5"]`, `"fill":"00FF00"`, `"bold":true`,
			`"type":"contains_text"`, `"text":"ab"`, `"color":"0000FF"`, `"formulas":["=100"]`, `"text":"Grain"`, `"type":"top10"`} {
			if !strings.Contains(got, want) {
				t.Errorf("LibreOffice lost %s", want)
			}
		}
		if strings.Contains(got, "duplicate_values") {
			t.Error("LibreOffice kept the deleted block")
		}
	})
}

// TestCondFormatsKeepDxf: a rule whose other settings change keeps the
// replaced rule's dxf when it shows as the plan's (C2:C10 E2's dxf 2
// holds a size and a theme colour read does not show), so the styles
// part is not written; a dxf that differs is a new entry.
func TestCondFormatsKeepDxf(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, cfBook())
		at := ops.AtSqref("Budget!C2:C10 E2")
		f := []string{"=MOD(ROW(C2),2)=0"}
		p := ops.NewPlan(&ops.RangeSetConditionalFormat{At: at, Rules: []cfRule{{Type: "expression", Formulas: f, Dxf: &ops.CondDxf{Fill: ops.Ptr("ffeb9c")}}}})
		out := filepath.Join(t.TempDir(), "out.xlsx")
		res, err := Run(in, p, Options{Out: out})
		if err != nil {
			t.Fatal(err)
		}
		if len(res.Parts) != 1 || !strings.HasSuffix(res.Parts[0], "sheet1.xml") {
			t.Errorf("parts %v, want the sheet only", res.Parts)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if part := partOf(t, written, "xl/worksheets/sheet1.xml"); !strings.Contains(part, `<conditionalFormatting sqref="C2:C10 E2"><cfRule type="expression" dxfId="2" priority="1"><formula>MOD(ROW(C2),2)=0</formula></cfRule></conditionalFormatting>`) {
			t.Errorf("sheet:\n%s", part)
		}
		p = ops.NewPlan(&ops.RangeSetConditionalFormat{At: at, Rules: []cfRule{{Type: "expression", Formulas: f, Dxf: &ops.CondDxf{Fill: ops.Ptr("FFEB9D")}}}})
		if res, err = Run(in, p, Options{DryRun: true}); err != nil || len(res.Parts) != 2 {
			t.Errorf("another dxf: parts %v %v, want the sheet and the styles part", res.Parts, err)
		}
	})
}

// TestCondFormatsInheritedDuplicatePriority: a sheet whose blocks share
// a priority (LibreOffice writes them so: libreoffice-core formats.xlsx
// in the corpus) takes a change to one rule that keeps its priority;
// a new rule given that priority is still refused.
func TestCondFormatsInheritedDuplicatePriority(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := cfBook()
		b.Sheets[1].Tail += `<conditionalFormatting sqref="D1"><cfRule type="uniqueValues" priority="1"/></conditionalFormatting>`
		in, _ := hlWrite(t, b)
		p := ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Other!D1"), Rules: []cfRule{{Type: "unique_values", Priority: ops.Ptr(1), StopIfTrue: ops.Ptr(true)}}})
		if _, err := Run(in, p, Options{DryRun: true}); err != nil {
			t.Errorf("keeping a shared priority: %v", err)
		}
		p = ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Other!E1"), Rules: []cfRule{{Type: "unique_values", Priority: ops.Ptr(1)}}})
		var e *cli.Error
		if _, err := Run(in, p, Options{DryRun: true}); !errors.As(err, &e) || e.Code != cli.CodeOperationFailed || e.Path != "ops[0].rules[0].priority" {
			t.Errorf("a new rule at a used priority: %v", err)
		}
	})
}

// TestCondFormatsDxfsOther: a dxfs list holding an mc:AlternateContent
// whose branches differ in entries shows no format for a rule naming an
// entry after it, with a note, and refuses a new format at the rule's
// dxf; a rule without a dxf is still written. Equal branches are
// covered by TestCondFormatDxfsAlternateContent.
func TestCondFormatsDxfsOther(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := cfBook()
		b.Dxfs = []string{`<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice Requires="hs"><dxf><font><b/></font></dxf><dxf><font><i/></font></dxf></mc:Choice><mc:Fallback><dxf><font><b/></font></dxf></mc:Fallback></mc:AlternateContent>`, cfDxfs[0]}
		in, before := hlWrite(t, b)
		c, err := read.Cells(before, read.CellsRequest{Range: "Budget!G1"}, read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		if len(c.ConditionalFormats) != 1 || c.ConditionalFormats[0].Rules[0].Dxf != nil || len(c.Notes) == 0 || !strings.Contains(c.Notes[0].Reason, "dxfs list holds an mc:AlternateContent whose branches differ") {
			t.Errorf("read %+v notes %+v", c.ConditionalFormats, c.Notes)
		}
		p := ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!J1"), Rules: []cfRule{{Type: "unique_values", Dxf: &ops.CondDxf{Bold: ops.Ptr(true)}}}})
		var e *cli.Error
		if _, err := Run(in, p, Options{DryRun: true}); !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != "ops[0].rules[0].dxf" {
			t.Errorf("a new dxf: %v", err)
		}
		p = ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!J1"), Rules: []cfRule{{Type: "unique_values"}}})
		if _, err := Run(in, p, Options{DryRun: true}); err != nil {
			t.Errorf("a rule without a dxf: %v", err)
		}
	})
}

// TestCondFormatsKeepStoredBytes: a rule sent back as read shows it
// keeps its stored bytes, attributes in another order (LibreOffice's
// and older writers') and values with a leading zero included, so the
// send-back writes nothing; the block's other rule, changed, is
// rewritten in the tool's form beside it.
func TestCondFormatsKeepStoredBytes(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := cfBook()
		kept := `<cfRule priority="1" dxfId="02" type="uniqueValues" stopIfTrue="true"/>`
		b.Sheets[1].Tail += `<conditionalFormatting sqref="D1">` + kept + `<cfRule type="duplicateValues" priority="2"/></conditionalFormatting>`
		in, _ := hlWrite(t, b)
		rules := []cfRule{{Type: "unique_values", StopIfTrue: ops.Ptr(true), Dxf: &ops.CondDxf{Fill: ops.Ptr("FFEB9C")}}, {Type: "duplicate_values"}}
		res, err := Run(in, ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Other!D1"), Rules: rules}), Options{DryRun: true})
		if err != nil || len(res.Parts) != 0 {
			t.Fatalf("send back: %v, parts %v", err, res.Parts)
		}
		rules[1].StopIfTrue = ops.Ptr(true)
		out := filepath.Join(t.TempDir(), "out.xlsx")
		if _, err := Run(in, ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Other!D1"), Rules: rules}), Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if part := partOf(t, written, "xl/worksheets/sheet2.xml"); !strings.Contains(part, `<conditionalFormatting sqref="D1">`+kept+`<cfRule type="duplicateValues" priority="2" stopIfTrue="1"/></conditionalFormatting>`) {
			t.Errorf("sheet:\n%s", part)
		}
	})
}
