package math

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// TestDelimiterLaTeX checks the LaTeX and the losses of delimiters that
// \left, \middle and \right cannot take as they stand: spacing
// characters and a full stop (which means no delimiter) go by code, and
// a value longer than the one character ECMA-376 allows (ST_Char) keeps
// its first and reports the rest.
func TestDelimiterLaTeX(t *testing.T) {
	const x, y = `<m:e><m:r><m:t>x</m:t></m:r></m:e>`, `<m:e><m:r><m:t>y</m:t></m:r></m:e>`
	for _, c := range []struct {
		name, props, entries, want string
		losses                     []Loss
	}{
		{"space", `<m:begChr m:val=" "/><m:endChr m:val=" "/>`, x, `\left\unicode{x20}x\right\unicode{x20}`, nil},
		{"full stop", `<m:begChr m:val="."/>`, x, `\left\unicode{x2E}x\right)`, nil},
		{"none", `<m:begChr m:val=""/>`, x, `\left.x\right)`, nil},
		{"no-break space separator", `<m:sepChr m:val="&#xA0;"/>`, x + y, `\left(x\middle\unicode{xA0}y\right)`, nil},
		{"long closing", `<m:endChr m:val=")NN"/>`, x, `\left(x\right)`, []Loss{{LossContent, "m:dPr/m:endChr after its first character", 1}}},
		{"long opening and separator", `<m:begChr m:val="⟨⟨"/><m:sepChr m:val=";;"/>`, x + y, `\left\langle x\middle;y\right)`,
			[]Loss{{LossContent, "m:dPr/m:begChr after its first character", 1}, {LossContent, "m:dPr/m:sepChr after its first character", 1}}},
		{"separator with one entry", `<m:sepChr m:val=";;"/>`, x, `\left(x\right)`, []Loss{{LossFormatting, "m:dPr/m:sepChr", 1}}},
	} {
		doc, err := tree.Parse([]byte(`<m:oMath xmlns:m="` + OMMLNS + `"><m:d><m:dPr>` + c.props + `</m:dPr>` + c.entries + `</m:d></m:oMath>`))
		if err != nil {
			t.Fatal(err)
		}
		got, _, losses := OMMLToLaTeX(doc.Root())
		if got != c.want || !slices.Equal(losses, c.losses) {
			t.Errorf("%s:\n got %s %v\nwant %s %v", c.name, got, losses, c.want, c.losses)
		}
		checkRoundTrip(t, c.name, doc.Root(), lossTally{})
	}
}

// TestEveryDelimiterCharacter checks that LaTeX carries each character
// XML can hold in the first two planes as an opening, separating and
// closing delimiter.
func TestEveryDelimiterCharacter(t *testing.T) {
	x := list{run{text: "x", sty: "i"}}
	for r := rune(1); r < 0x20000; r++ {
		if !xmlscan.IsXMLChar(r) {
			continue
		}
		c := string(r)
		eq := equation{lines: []list{{delim{beg: c, sep: c, end: c, entries: []list{x, x}}}}}
		latex := writeEquation(eq)
		back, err := parseEquation(latex, false)
		if err != nil || keyOf(back) != keyOf(eq) {
			t.Errorf("%U: %s reads back as %s, %v", r, latex, keyOf(back), err)
		}
	}
}
