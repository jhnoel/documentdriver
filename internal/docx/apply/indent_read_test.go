package apply

import (
	"bytes"
	"fmt"
	"os"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// indentStyles are runPropsStyles with paragraph styles whose indents
// are in characters (as East Asian templates give them, cjklist30.docx
// and tableCurrupt.docx), which override the twips beside them.
const indentStyles = `<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">` +
	`<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>` +
	`<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>` +
	`<w:style w:type="paragraph" w:styleId="Chars"><w:name w:val="Chars"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:leftChars="200" w:left="480"/></w:pPr></w:style>` +
	`<w:style w:type="paragraph" w:styleId="FirstChars"><w:name w:val="FirstChars"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:firstLineChars="200" w:firstLine="420"/></w:pPr></w:style>` +
	`</w:styles>`

// indentCase is a paragraph's style ("" for none) and direct w:ind, the
// declarations read must show on it and the CSS properties it must not
// show a length for, and a change: the property the html sets, its
// value, and the w:ind attributes the written paragraph must have and
// must not have.
type indentCase struct {
	name, style, ind string
	shows, hides     []string
	prop, value      string
	has, hasNot      []string
}

// indentCases are the w:ind forms of ECMA-376 Part 1 §17.3.1.12 read
// shows or leaves out: the strict margins (w:start, w:end, a universal
// measure included), character units (nonzero overrides the twips, zero
// does not; inherited per attribute from the style), and w:left beside
// a w:start that disagrees with it.
var indentCases = []indentCase{
	{"start and end", "", `<w:ind w:start="720" w:end="360"/>`, []string{"margin-left:36pt", "margin-right:18pt"}, nil,
		"margin-left", "50pt", []string{`w:left="1000"`, `w:end="360"`}, []string{"w:start="}},
	{"end only", "", `<w:ind w:end="7"/>`, []string{"margin-right:0.35pt"}, []string{"margin-left"},
		"margin-right", "50pt", []string{`w:right="1000"`}, []string{"w:end="}},
	{"start universal measure", "", `<w:ind w:start="-14.15pt"/>`, []string{"margin-left:-14.15pt"}, nil,
		"margin-left", "50pt", []string{`w:left="1000"`}, []string{"w:start="}},
	{"left chars", "", `<w:ind w:leftChars="200" w:left="420"/>`, nil, []string{"margin-left"},
		"margin-left", "21pt", []string{`w:left="420"`}, []string{"w:leftChars="}},
	{"start chars", "", `<w:ind w:startChars="100" w:start="210" w:end="360"/>`, []string{"margin-right:18pt"}, []string{"margin-left"},
		"margin-left", "50pt", []string{`w:left="1000"`, `w:end="360"`}, []string{"w:startChars=", "w:start="}},
	{"right chars", "", `<w:ind w:rightChars="300" w:right="630"/>`, nil, []string{"margin-right"},
		"margin-right", "50pt", []string{`w:right="1000"`}, []string{"w:rightChars="}},
	{"zero chars", "", `<w:ind w:leftChars="0" w:left="420"/>`, []string{"margin-left:21pt"}, nil,
		"margin-left", "50pt", []string{`w:left="1000"`}, []string{"w:leftChars="}},
	{"first line chars", "", `<w:ind w:firstLineChars="240" w:firstLine="480"/>`, nil, []string{"text-indent"},
		"text-indent", "10pt", []string{`w:firstLine="200"`}, []string{"w:firstLineChars="}},
	{"hanging chars", "", `<w:ind w:left="455" w:hangingChars="216" w:hanging="455"/>`, []string{"margin-left:22.75pt"}, []string{"text-indent"},
		"text-indent", "-10pt", []string{`w:hanging="200"`, `w:left="455"`}, []string{"w:hangingChars="}},
	{"style chars cancelled", "Chars", `<w:ind w:leftChars="0"/>`, []string{"margin-left:24pt"}, nil,
		"margin-left", "50pt", []string{`w:left="1000"`, `w:leftChars="0"`}, nil},
	{"style chars over twips", "Chars", `<w:ind w:left="720"/>`, nil, []string{"margin-left"},
		"margin-left", "36pt", []string{`w:left="720"`, `w:leftChars="0"`}, nil},
	{"style first line chars", "FirstChars", `<w:ind w:firstLine="720"/>`, nil, []string{"text-indent"},
		"text-indent", "-10pt", []string{`w:hanging="200"`, `w:firstLineChars="0"`}, []string{"w:firstLine="}},
	{"left and start differ", "", `<w:ind w:left="720" w:start="360"/>`, nil, []string{"margin-left"},
		"margin-left", "36pt", []string{`w:left="720"`}, []string{"w:start="}},
	{"left and start agree", "", `<w:ind w:left="720" w:start="720"/>`, []string{"margin-left:36pt"}, nil,
		"margin-left", "50pt", []string{`w:left="1000"`}, []string{"w:start="}},
}

// indentDocx writes indentCases[i]'s paragraph (address 000000C<i>) as
// a document with indentStyles, returning its path and the address.
func indentDocx(t *testing.T, i int) (path, id string) {
	t.Helper()
	c := indentCases[i]
	id = fmt.Sprintf("%08X", 0xC0+i)
	ppr := c.ind
	if c.style != "" {
		ppr = `<w:pStyle w:val="` + c.style + `"/>` + ppr
	}
	body := `<w:p w14:paraId="` + id + `"><w:pPr>` + ppr + `</w:pPr><w:r><w:t>x</w:t></w:r></w:p>`
	return runPropsDocx(t, body, indentStyles), id
}

// startTag returns the start tag of element el.
func startTag(el string) string {
	if i := strings.IndexByte(el, '>'); i >= 0 {
		return el[:i+1]
	}
	return el
}

// checkIndentShown fails unless the start tag of paragraph element el
// shows each of c's declarations and no length for any of c's hidden
// properties.
func checkIndentShown(t *testing.T, what string, c indentCase, el string) {
	t.Helper()
	tag := startTag(el)
	for _, s := range c.shows {
		if !strings.Contains(tag, s) {
			t.Errorf("%s: read shows %s, want %s in it", what, tag, s)
		}
	}
	for _, p := range c.hides {
		if regexp.MustCompile(p + `:[-0-9]`).MatchString(tag) {
			t.Errorf("%s: read shows %s, want no length for %s", what, tag, p)
		}
	}
}

// TestReadIndentForms: read shows the indent every w:ind form gives
// (ECMA-376 Part 1 §17.3.1.12) and leaves out what it cannot derive:
// w:start and w:end are the margins when w:left and w:right are absent
// (a universal measure read to the twip), a nonzero character-unit
// attribute overrides its indent's twips (its length depends on the
// font, so read shows none), a zero one does not, and each is inherited
// attribute by attribute from the style.
func TestReadIndentForms(t *testing.T) {
	for i, c := range indentCases {
		path, id := indentDocx(t, i)
		_, els := paragraphElements(readMarkup(t, path))
		checkIndentShown(t, c.name, c, els[id])
	}
}

// TestReplaceIndentIdentity: read's markup of a paragraph with each
// indent form, sent back through paragraph.replace, writes nothing in
// either mode.
func TestReplaceIndentIdentity(t *testing.T) {
	for i, c := range indentCases {
		src, id := indentDocx(t, i)
		_, els := paragraphElements(readMarkup(t, src))
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			r := commit(t, path, planOf(t, path, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: els[id]}))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
			}
			after, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			if !bytes.Equal(before, after) || len(r.Parts) != 0 {
				t.Errorf("%s %s: sending back %s wrote %v:\n%s", c.name, mode, els[id], r.Parts, bodyParagraph(mainXML(t, path), id))
			}
		}
	}
}

// withIndent is read's paragraph element el with its inline style's
// declaration of prop set to value, and the key of data-indent-chars
// that states the same indent in characters taken out (an indent given
// both ways is refused: ruling B7).
func withIndent(el, prop, value string) string {
	el = withoutCharsKey(el, prop)
	tag := startTag(el)
	re := regexp.MustCompile(` style="([^"]*)"`)
	m := re.FindStringSubmatch(tag)
	if m == nil {
		return strings.Replace(el, tag, strings.TrimSuffix(tag, ">")+` style="`+prop+":"+value+`;">`, 1)
	}
	decl := regexp.MustCompile(prop + `:[^;]*;?`)
	css := decl.ReplaceAllString(m[1], "")
	if css != "" && !strings.HasSuffix(css, ";") {
		css += ";"
	}
	return strings.Replace(el, m[0], ` style="`+css+prop+":"+value+`;"`, 1)
}

// checkIndentWritten fails unless paragraph id of the document at path,
// its w:pPrChange set aside, has each attribute of has and none of
// hasNot.
func checkIndentWritten(t *testing.T, what, path, id string, has, hasNot []string) {
	t.Helper()
	p := bodyParagraph(mainXML(t, path), id)
	current := strings.Replace(p, pPrChangeRe.FindString(p), "", 1)
	for _, s := range has {
		if !strings.Contains(current, s) {
			t.Errorf("%s: want %s in\n%s", what, s, p)
		}
	}
	for _, s := range hasNot {
		if strings.Contains(current, s) {
			t.Errorf("%s: want no %s in\n%s", what, s, p)
		}
	}
}

// TestReplaceIndentChange: paragraph.replace whose html changes an
// indent of a paragraph in each form writes the twips form (w:left,
// w:right, w:firstLine or w:hanging) in place of the form it had,
// cancels a character-unit indent the style gives with a zero, and
// read then shows the html's value, in either mode (tracked, the
// change accepted).
func TestReplaceIndentChange(t *testing.T) {
	for i, c := range indentCases {
		src, id := indentDocx(t, i)
		_, els := paragraphElements(readMarkup(t, src))
		html := withIndent(els[id], c.prop, c.value)
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			r := commit(t, path, planOf(t, path, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: html}))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
			}
			what := c.name + " " + mode
			checkIndentWritten(t, what, path, id, c.has, c.hasNot)
			if mode == laws.Track {
				commit(t, path, planOf(t, path, laws.Direct, settle("all", "accept")))
			}
			_, after := paragraphElements(readMarkup(t, path))
			if want := c.prop + ":" + c.value; !strings.Contains(startTag(after[id]), want) {
				t.Errorf("%s: sent %s, read shows %s, want %s in it", what, html, startTag(after[id]), want)
			}
		}
	}
}

// TestFormatParagraphIndentForms: paragraph.format setting an indent of
// a paragraph in each form writes the twips form in place of the form
// it had (cancelling a style's character-unit indent with a zero), and
// read then shows the value set, in either mode (tracked, the change
// accepted).
func TestFormatParagraphIndentForms(t *testing.T) {
	for i, c := range indentCases {
		src, id := indentDocx(t, i)
		pt := strings.TrimSuffix(c.value, "pt")
		var v float64
		if _, err := fmt.Sscan(pt, &v); err != nil {
			t.Fatal(err)
		}
		f := &ops.FormatParagraph{At: ops.ParagraphTargets{Items: []ops.ParagraphAddress{ops.ParagraphAddress(id)}}}
		sp := new(ops.SignedPoints(int64(v * 20)))
		switch c.prop {
		case "margin-left":
			f.IndentLeft = sp
		case "margin-right":
			f.IndentRight = sp
		case "text-indent":
			f.FirstLineIndent = sp
		}
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			r := commit(t, path, planOf(t, path, mode, f))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
			}
			what := c.name + " " + mode
			checkIndentWritten(t, what, path, id, c.has, c.hasNot)
			if mode == laws.Track {
				commit(t, path, planOf(t, path, laws.Direct, settle("all", "accept")))
			}
			_, after := paragraphElements(readMarkup(t, path))
			if want := c.prop + ":" + c.value; !strings.Contains(startTag(after[id]), want) {
				t.Errorf("%s: read shows %s, want %s in it", what, startTag(after[id]), want)
			}
		}
	}
}
