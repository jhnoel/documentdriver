package apply

import (
	"fmt"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// indentSwitchCase is a paragraph's old direct property element, the
// html's inline style, what read shows after the write, and the
// attributes the written element must have and must not have.
type indentSwitchCase struct {
	name, old, css, shows string
	has, hasNot           []string
}

// indentSwitchCases switch an indent between first-line and hanging, a
// margin from its strict name (w:start, w:end) to the one the html
// writes, an indent given in characters (which Word lets override the
// twips) to twips, and a line height between a multiple and points.
var indentSwitchCases = []indentSwitchCase{
	{"first line to hanging", `<w:ind w:left="720" w:firstLine="360"/>`, "margin-left:36pt;text-indent:-18pt", "text-indent:-18pt",
		[]string{`w:left="720"`, `w:hanging="360"`}, []string{"w:firstLine="}},
	{"hanging to first line", `<w:ind w:left="720" w:hanging="360"/>`, "margin-left:36pt;text-indent:18pt", "text-indent:18pt",
		[]string{`w:left="720"`, `w:firstLine="360"`}, []string{"w:hanging="}},
	{"chars to twips", `<w:ind w:firstLineChars="200" w:firstLine="420"/>`, "text-indent:-18pt", "text-indent:-18pt",
		[]string{`w:hanging="360"`}, []string{"w:firstLine=", "w:firstLineChars=", "w:hangingChars="}},
	{"hanging chars to first line", `<w:ind w:hangingChars="100" w:hanging="210"/>`, "text-indent:18pt", "text-indent:18pt",
		[]string{`w:firstLine="360"`}, []string{"w:hanging=", "w:hangingChars=", "w:firstLineChars="}},
	{"start and end", `<w:ind w:start="720" w:end="360"/>`, "margin-left:72pt;margin-right:36pt", "margin-left:72pt",
		[]string{`w:left="1440"`, `w:right="720"`}, []string{"w:start=", "w:end="}},
	{"left chars to twips", `<w:ind w:leftChars="200" w:left="420"/>`, "margin-left:36pt", "margin-left:36pt",
		[]string{`w:left="720"`}, []string{"w:leftChars=", "w:startChars="}},
	{"exact to multiple", `<w:spacing w:line="240" w:lineRule="exact"/>`, "line-height:1.5", "line-height:1.5",
		[]string{`w:line="360"`}, []string{`w:lineRule="exact"`, `w:lineRule="atLeast"`}},
	{"at least to multiple", `<w:spacing w:line="240" w:lineRule="atLeast"/>`, "line-height:2", "line-height:2",
		[]string{`w:line="480"`}, []string{`w:lineRule="exact"`, `w:lineRule="atLeast"`}},
	{"multiple to points", `<w:spacing w:line="360" w:lineRule="auto"/>`, "line-height:12pt", "line-height:12pt",
		[]string{`w:line="240"`, `w:lineRule="exact"`}, []string{`w:lineRule="auto"`}},
}

// pPrChangeRe matches a paragraph's w:pPrChange.
var pPrChangeRe = regexp.MustCompile(`<w:pPrChange .*?</w:pPrChange>`)

// TestReplaceIndentSwitch: paragraph.replace whose html switches a
// paragraph property to another form replaces the other form's
// attributes, so the paragraph never holds both (w:firstLine beside
// w:hanging, w:start beside w:left, a characters indent beside the
// twips one, an exact rule under a multiple). Directly, read shows the
// html's value; tracked, the w:pPrChange records the old element.
func TestReplaceIndentSwitch(t *testing.T) {
	for i, c := range indentSwitchCases {
		id := fmt.Sprintf("%08X", 0xA0+i)
		body := `<w:p w14:paraId="` + id + `"><w:pPr>` + c.old + `</w:pPr><w:r><w:t>x</w:t></w:r></w:p>`
		src := runPropsDocx(t, body, runPropsStyles)
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			r := commit(t, path, opsText(t, path, mode, replaceOp(id, `<p style="`+c.css+`">x</p>`)))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
			}
			p := bodyParagraph(mainXML(t, path), id)
			change := pPrChangeRe.FindString(p)
			current := strings.Replace(p, change, "", 1)
			for _, s := range c.has {
				if !strings.Contains(current, s) {
					t.Errorf("%s %s: want %s in\n%s", c.name, mode, s, p)
				}
			}
			for _, s := range c.hasNot {
				if strings.Contains(current, s) {
					t.Errorf("%s %s: want no %s in\n%s", c.name, mode, s, p)
				}
			}
			if mode == laws.Track {
				if !strings.Contains(change, c.old) {
					t.Errorf("%s: the w:pPrChange does not record %s:\n%s", c.name, c.old, p)
				}
				continue
			}
			if change != "" {
				t.Errorf("%s direct: recorded a change:\n%s", c.name, p)
			}
			if _, els := paragraphElements(readMarkup(t, path)); !strings.Contains(els[id], c.shows) {
				t.Errorf("%s direct: read shows %s, want %s in it", c.name, els[id], c.shows)
			}
		}
	}
}

// TestFormatParagraphStrictMargins: paragraph.format setting a left or
// right indent on a paragraph whose w:ind names it w:start or w:end
// writes w:left or w:right in its place, never both, in either mode.
func TestFormatParagraphStrictMargins(t *testing.T) {
	body := `<w:p w14:paraId="000000F0"><w:pPr><w:ind w:start="720" w:end="360"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`
	src := runPropsDocx(t, body, runPropsStyles)
	op := `[{"op":"paragraph.format","at":"000000F0","indent_left":72,"indent_right":36}]`
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, src)
		r := commit(t, path, opsText(t, path, mode, op))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", mode, r.Outcome, r.Diagnostic)
		}
		p := bodyParagraph(mainXML(t, path), "000000F0")
		current := strings.Replace(p, pPrChangeRe.FindString(p), "", 1)
		for _, s := range []string{`w:left="1440"`, `w:right="720"`} {
			if !strings.Contains(current, s) {
				t.Errorf("%s: want %s in\n%s", mode, s, p)
			}
		}
		for _, s := range []string{"w:start=", "w:end="} {
			if strings.Contains(current, s) {
				t.Errorf("%s: want no %s in\n%s", mode, s, p)
			}
		}
	}
}
