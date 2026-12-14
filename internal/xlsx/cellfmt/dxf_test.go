package cellfmt

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// mustJSON is f as read shows it.
func mustJSON(t *testing.T, f Format) string {
	t.Helper()
	b, err := cli.Marshal(f)
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// TestOfDxf: dxfs as Excel and other writers store them (the corpus
// file each comes from is named), shown in range.format's fields with
// the reasons for what they leave out.
func TestOfDxf(t *testing.T) {
	for _, c := range []struct {
		name, dxf, want string
		why             []string
	}{
		{"Excel's light red fill with dark red text (apache-poi NewStyleConditionalFormattings.xlsx)",
			`<dxf><font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill></dxf>`, `{"color":"9C0006","fill":"FFC7CE"}`, nil},
		{"bold, not italic, thin automatic borders (apache-poi ConditionalFormattingSamples.xlsx, dxf 61)",
			`<dxf><font><b/><i val="0"/></font><fill><patternFill><bgColor rgb="FF00B0F0"/></patternFill></fill><border><left style="thin"><color auto="1"/></left><right style="thin"><color auto="1"/></right><top style="thin"><color auto="1"/></top><bottom style="thin"><color auto="1"/></bottom><vertical/><horizontal/></border></dxf>`,
			`{"bold":true,"italic":false,"fill":"00B0F0","border":"thin"}`, nil},
		{"a solid fill with the automatic pattern colour (open-xml-sdk missingcalcchainpart.xlsx)",
			`<dxf><font><u val="none"/></font><fill><patternFill patternType="solid"><fgColor indexed="64"/><bgColor rgb="FFE6E6E6"/></patternFill></fill></dxf>`, `{"underline":false,"fill":"E6E6E6"}`, nil},
		{"legacy font resets and a number format (apache-poi ConditionalFormattingSamples.xlsx, dxf 64)",
			`<dxf><font><condense val="0"/><extend val="0"/><color rgb="FF9C6500"/></font><numFmt numFmtId="177" formatCode="0"/></dxf>`, `{"color":"9C6500"}`, []string{ReasonDxfFont, ReasonDxfNumFmt}},
		{"a pattern colour and a theme fill (apache-poi ConditionalFormattingSamples.xlsx, dxf 63)",
			`<dxf><fill><patternFill patternType="solid"><fgColor rgb="FF00B0F0"/><bgColor theme="4" tint="0.8"/></patternFill></fill></dxf>`, `{}`, []string{ReasonDxfFill}},
		{"a bottom border only (apache-poi StructuredRefs-lots-with-lookups.xlsx)",
			`<dxf><border><bottom style="thin"><color auto="1"/></bottom><vertical/><horizontal/></border></dxf>`, `{}`, []string{ReasonBorderEdges}},
		{"a pattern fill", `<dxf><fill><patternFill patternType="darkVertical"><bgColor rgb="FFFFC7CE"/></patternFill></fill><alignment horizontal="center"/></dxf>`, `{}`, []string{ReasonPattern, ReasonDxfOther}},
		{"not a dxf", `<dxf><font>`, `{}`, []string{ReasonUnreadable}},
	} {
		f, why := OfDxf(c.dxf)
		if got := mustJSON(t, f); got != c.want || !slices.Equal(why, c.why) {
			t.Errorf("%s:\n got %s %q\nwant %s %q", c.name, got, why, c.want, c.why)
		}
	}
}
