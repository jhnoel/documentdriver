package apply

import (
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// paraDefaultsStyles are styles with document default paragraph
// properties (spacing after 20pt at a line of 1⅔, a left indent of
// 36pt with an 18pt first line, justified) and no default paragraph
// style, so read shows them as CSS on every paragraph that names no
// style, as LibreOffice's exports do (calendar3.docx). Quote is a
// paragraph style that adds 12pt before.
const paraDefaultsStyles = `<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">` +
	`<w:docDefaults><w:pPrDefault><w:pPr><w:spacing w:after="400" w:line="400" w:lineRule="auto"/><w:ind w:left="720" w:firstLine="360"/><w:jc w:val="both"/></w:pPr></w:pPrDefault></w:docDefaults>` +
	`<w:style w:type="paragraph" w:styleId="Normal"><w:name w:val="Normal"/></w:style>` +
	`<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:pPr><w:spacing w:before="240"/></w:pPr></w:style>` +
	`</w:styles>`

// paraDefaultsBody is the fixture's body: a paragraph with no
// properties (A), one with direct spacing after 0 (B) and one with
// direct spacing before 6pt and a right indent (C).
const paraDefaultsBody = `<w:p w14:paraId="0000003A"><w:r><w:t>Plain</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000003B"><w:pPr><w:spacing w:after="0"/></w:pPr><w:r><w:t>Tight</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000003C"><w:pPr><w:spacing w:before="120"/><w:ind w:right="240"/></w:pPr><w:r><w:t>Before</w:t></w:r></w:p>`

// paraOf is the w:p of document XML x with paragraph id.
func paraOf(x, id string) string {
	return regexp.MustCompile(`<w:p w14:paraId="` + id + `".*?</w:p>`).FindString(x)
}

// TestReplaceKeepsInheritedParagraphCSS: where read shows the paragraph
// properties a paragraph inherits from the document defaults (no
// default paragraph style), sending read's markup back writes nothing in
// either mode, an edit of the text keeps them inherited, and a changed
// property writes that property alone; a value equal to the inherited
// one that a direct value overrides is still written.
func TestReplaceKeepsInheritedParagraphCSS(t *testing.T) {
	src := runPropsDocx(t, paraDefaultsBody, paraDefaultsStyles)
	m, err := markupOf(mustRead(t, src))
	if err != nil {
		t.Fatal(err)
	}
	ids, els := paragraphElements(m)
	if len(ids) != 3 {
		t.Fatalf("read shows %d paragraphs: %s", len(ids), m)
	}
	for _, id := range ids {
		for _, want := range []string{"line-height:1.6666666666666667", "margin-left:36pt", "text-align:justify", "text-indent:18pt"} {
			if !strings.Contains(els[id], want) {
				t.Fatalf("%s: read does not show the inherited %s: %s", id, want, els[id])
			}
		}
	}
	orig := mainXML(t, src)
	for _, id := range ids {
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			c := commit(t, path, planOf(t, path, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: els[id]}))
			if c.Outcome != Committed || len(c.Parts) != 0 {
				t.Errorf("%s %s: identity: %s %v %+v\n%s", id, mode, c.Outcome, c.Parts, c.Diagnostic, paraOf(mainXML(t, path), id))
			}
		}
	}

	cases := []struct {
		name, id, mode string
		edit           func(string) string
		// want is the paragraph's properties after the edit ("" for
		// none).
		want string
	}{
		{"text", "0000003A", laws.Direct, func(s string) string { return strings.Replace(s, "Plain", "Plainer", 1) }, ""},
		{"text", "0000003A", laws.Track, func(s string) string { return strings.Replace(s, "Plain", "Plainer", 1) }, ""},
		{"after", "0000003A", laws.Direct, func(s string) string { return strings.Replace(s, "margin-bottom:20pt", "margin-bottom:10pt", 1) },
			`<w:pPr><w:spacing w:after="200"/></w:pPr>`},
		{"after", "0000003A", laws.Track, func(s string) string { return strings.Replace(s, "margin-bottom:20pt", "margin-bottom:10pt", 1) },
			`<w:pPr><w:spacing w:after="200"/><w:pPrChange w:id="1" w:author="Ann" w:date="2026-01-01T00:00:00Z"><w:pPr></w:pPr></w:pPrChange></w:pPr>`},
		{"align", "0000003A", laws.Direct, func(s string) string { return strings.Replace(s, "text-align:justify", "text-align:center", 1) },
			`<w:pPr><w:jc w:val="center"/></w:pPr>`},
		{"line", "0000003C", laws.Direct, func(s string) string {
			return strings.Replace(s, "line-height:1.6666666666666667", "line-height:2", 1)
		}, `<w:pPr><w:spacing w:before="120" w:line="480"/><w:ind w:right="240"/></w:pPr>`},
		{"indent", "0000003C", laws.Direct, func(s string) string { return strings.Replace(s, "text-indent:18pt", "text-indent:-9pt", 1) },
			`<w:pPr><w:spacing w:before="120"/><w:ind w:right="240" w:hanging="180"/></w:pPr>`},
		// The inherited after (20pt) sent over B's direct 0 is a change.
		{"override", "0000003B", laws.Direct, func(s string) string { return strings.Replace(s, "margin-bottom:0pt", "margin-bottom:20pt", 1) },
			`<w:pPr><w:spacing w:after="400"/></w:pPr>`},
		// A style the html sets gives its own properties: its 12pt before
		// sent with it is inherited too.
		{"style", "0000003A", laws.Direct, func(s string) string {
			return strings.Replace(s, `<p id="0000003A" style="`, `<p id="0000003A" data-style="Quote" style="margin-top:12pt;`, 1)
		}, `<w:pPr><w:pStyle w:val="Quote"/></w:pPr>`},
	}
	for _, c := range cases {
		path := laws.Private(t, src)
		html := c.edit(els[c.id])
		if html == els[c.id] {
			t.Fatalf("%s: the edit changed nothing in %s", c.name, html)
		}
		r := commit(t, path, planOf(t, path, c.mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(c.id), HTML: html}))
		if r.Outcome != Committed {
			t.Fatalf("%s %s: %s %+v", c.name, c.mode, r.Outcome, r.Diagnostic)
		}
		got := paraOf(mainXML(t, path), c.id)
		ppr := regexp.MustCompile(`<w:pPr>.*</w:pPr>`).FindString(got)
		if ppr != c.want {
			t.Errorf("%s %s: properties %s, want %s", c.name, c.mode, ppr, c.want)
		}
		// Untargeted paragraphs keep their bytes.
		for _, other := range ids {
			if other != c.id && paraOf(mainXML(t, path), other) != paraOf(orig, other) {
				t.Errorf("%s %s: %s changed", c.name, c.mode, other)
			}
		}
		if c.mode == laws.Direct {
			after, err := markupOf(mustRead(t, path))
			if err != nil {
				t.Fatal(err)
			}
			if _, now := paragraphElements(after); now[c.id] != html && c.name != "style" {
				t.Errorf("%s: read after write %s, want %s", c.name, now[c.id], html)
			}
		}
	}
}

// TestReplaceInheritedParagraphLaws runs paragraph.replace's value laws
// (direct mode) on the document-defaults fixture: read's markup of every
// paragraph sent back writes nothing, a changed letter reads back as
// sent, and the plan is atomic and sequences.
func TestReplaceInheritedParagraphLaws(t *testing.T) {
	var rep laws.Report
	replaceValueSuite().Check(t, runPropsDocx(t, paraDefaultsBody, paraDefaultsStyles), 3, &rep)
	if rep.IdentityPlans != 1 || rep.InverseOK == 0 {
		t.Errorf("laws exercised too little: %s", rep)
	}
	t.Logf("paragraph.replace: %s", rep)
}

// TestReplaceRefusalsNamed: each refusal paragraph.replace's table
// entry names (help lists them) is the one it makes, in both modes, on a
// paragraph holding that content, at the path and with the words the
// entry gives.
func TestReplaceRefusalsNamed(t *testing.T) {
	bodies := map[string]string{
		"a field that is not one placeholder":              `<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r><w:t>open</w:t></w:r>`,
		"a tracked change that cannot be safely preserved": `<w:ins w:id="1" w:author="Other" w:date="2020-01-01T00:00:00Z"><w:r><w:t>theirs</w:t></w:r></w:ins>`,
		"a comment that cannot be safely preserved":        `<w:commentRangeStart w:id="0"/><w:r><w:t>noted</w:t></w:r><w:commentRangeEnd w:id="0"/>`,
	}
	var def *ops.OpDef
	for i := range ops.Ops {
		if ops.Ops[i].Name == "paragraph.replace" {
			def = &ops.Ops[i]
		}
	}
	if def == nil || len(def.Refuses) != len(bodies) {
		t.Fatalf("paragraph.replace names %v, want one refusal per fixture", def)
	}
	for _, r := range def.Refuses {
		body, ok := bodies[r.Gist]
		if !ok {
			t.Errorf("no fixture for %q", r.Gist)
			continue
		}
		src := runPropsDocx(t, `<w:p w14:paraId="0000004A">`+body+`</w:p>`, runPropsStyles)
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			c, err := runText(path, planOf(t, path, mode, &ops.ReplaceParagraph{At: "0000004A", HTML: "x"}), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if c.Outcome != Rejected || c.Diagnostic.Code != r.Code || c.Diagnostic.Path != "ops[0]."+r.Path || !strings.Contains(c.Diagnostic.Message, "contains "+r.Gist) {
				t.Errorf("%s %s: %s %+v", r.Gist, mode, c.Outcome, c.Diagnostic)
			}
		}
	}
}
