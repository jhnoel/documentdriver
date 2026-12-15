package apply

import (
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// trackLinkWordBody is the fixture of tracked word changes inside inline
// wrappers: a link between plain runs, as FDO77715 paragraph 7FC18E94
// holds one (A); a link of two runs holding a simple field (B); a smart
// tag (C); custom XML holding a link (D).
const trackLinkWordBody = `<w:p w14:paraId="0000007A"><w:r><w:t>(</w:t></w:r>` +
	`<w:hyperlink xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rId2" w:history="1"><w:r><w:rPr><w:sz w:val="25"/></w:rPr><w:t>see the opinion page now</w:t></w:r></w:hyperlink>` +
	`<w:r><w:t xml:space="preserve"> tm)</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000007B"><w:hyperlink xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rId2"><w:r><w:t xml:space="preserve">page </w:t></w:r>` +
	`<w:fldSimple w:instr=" PAGE "><w:r><w:t>3</w:t></w:r></w:fldSimple><w:r><w:t xml:space="preserve"> to go there</w:t></w:r></w:hyperlink></w:p>` +
	`<w:p w14:paraId="0000007C"><w:r><w:t xml:space="preserve">In </w:t></w:r><w:smartTag w:uri="urn:example" w:element="place"><w:smartTagPr><w:attr w:name="x" w:val="y"/></w:smartTagPr><w:r><w:t>New York City hall</w:t></w:r></w:smartTag></w:p>` +
	`<w:p w14:paraId="0000007D"><w:customXml w:element="note"><w:r><w:t xml:space="preserve">read </w:t></w:r><w:hyperlink xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rId2"><w:r><w:t>the whole story here</w:t></w:r></w:hyperlink></w:customXml></w:p>`

// trackLinkWordRels is the fixture's link relationship.
var trackLinkWordRels = `<Relationship Id="rId2" Type="` + ctypes.RelHyperlink + `" Target="http://h.example/a" TargetMode="External"/>`

// TestReplaceTrackLinkWord: a tracked paragraph.replace that changes a
// word inside a link, a smart tag or custom XML records that word alone,
// inside the innermost of those elements holding it, and the elements
// stay (as many as there were, their start tags as they were); a simple field beside the word stays as it is. Accepting reads
// as the html, rejecting as the input, the final and original views show
// the same, and the change-mode law holds.
func TestReplaceTrackLinkWord(t *testing.T) {
	src := runPropsDocx(t, trackLinkWordBody, runPropsStyles, trackLinkWordRels)
	_, els := paragraphElements(readMarkup(t, src))
	for _, c := range []struct {
		name, at, old, new string
		del, ins           string
		wrapper, inner     string
		start, keep        string
	}{
		{"middle word", "0000007A", "opinion", "Qzxv", "opinion", "Qzxv", "hyperlink", "hyperlink", `<w:hyperlink xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rId2" w:history="1">`, ""},
		{"first word", "0000007A", "see the", "saw the", "see", "saw", "hyperlink", "hyperlink", `r:id="rId2" w:history="1">`, ""},
		{"last word", "0000007A", "now", "then", "now", "then", "hyperlink", "hyperlink", `r:id="rId2" w:history="1">`, ""},
		{"word added", "0000007A", "the opinion", "the bold opinion", "", "bold ", "hyperlink", "hyperlink", `r:id="rId2" w:history="1">`, ""},
		{"beside a field", "0000007B", "to go there", "to run there", "go", "run", "hyperlink", "hyperlink", `r:id="rId2">`, `<w:fldSimple w:instr=" PAGE "><w:r><w:t>3</w:t></w:r></w:fldSimple>`},
		{"smart tag", "0000007C", "City", "Town", "City", "Town", "smartTag", "smartTag", `<w:smartTag w:uri="urn:example" w:element="place"><w:smartTagPr><w:attr w:name="x" w:val="y"/></w:smartTagPr>`, ""},
		{"link in custom xml", "0000007D", "whole", "full", "whole", "full", "customXml", "hyperlink", `<w:customXml w:element="note">`, `r:id="rId2">`},
	} {
		orig := els[c.at]
		if !strings.Contains(orig, c.old) {
			t.Fatalf("%s: %q not in %s", c.name, c.old, orig)
		}
		want := strings.Replace(orig, c.old, c.new, 1)
		html := strings.TrimSuffix(strings.SplitN(want, ">", 2)[1], "</p>")
		op := replaceOp(c.at, html)
		path := laws.Private(t, src)
		r := commit(t, path, opsText(t, path, laws.Track, op))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", c.name, r.Outcome, r.Diagnostic)
		}
		p := bodyParagraph(mainXML(t, path), c.at)
		if del, ins := revised(p); del != c.del || ins != c.ins {
			t.Errorf("%s: deleted %q and inserted %q, want %q and %q: %s", c.name, del, ins, c.del, c.ins, p)
		}
		if n, was := strings.Count(p, "<w:"+c.wrapper+" "), strings.Count(bodyParagraph(trackLinkWordBody, c.at), "<w:"+c.wrapper+" "); n != was {
			t.Errorf("%s: %d w:%s elements, want the %d: %s", c.name, n, c.wrapper, was, p)
		}
		if !strings.Contains(p, c.start) {
			t.Errorf("%s: the w:%s lost its start %s: %s", c.name, c.wrapper, c.start, p)
		}
		if c.keep != "" && !strings.Contains(p, c.keep) {
			t.Errorf("%s: %s is not kept: %s", c.name, c.keep, p)
		}
		inner := regexp.MustCompile(`<w:` + c.inner + ` .*?</w:` + c.inner + `>`).FindString(p)
		if del, ins := revised(inner); del != c.del || ins != c.ins {
			t.Errorf("%s: the revision is not inside the w:%s: %s", c.name, c.inner, p)
		}
		for _, s := range []struct {
			accept bool
			want   string
		}{{true, want}, {false, orig}} {
			view := map[bool]string{true: "final", false: "original"}[s.accept]
			res, err := read.Read(mustRead(t, path), "document", view, read.Options{Equation: math.OMMLToLaTeX})
			if err != nil {
				t.Fatal(err)
			}
			m, _ := res.Object()["markup"].(string)
			if _, got := paragraphElements(m); got[c.at] != s.want {
				t.Errorf("%s, %s view: reads\n%s\nwant\n%s", c.name, view, got[c.at], s.want)
			}
			out := filepath.Join(t.TempDir(), "settled.docx")
			if err := settleFile(path, out, s.accept); err != nil {
				t.Fatal(err)
			}
			if _, got := paragraphElements(readMarkup(t, out)); got[c.at] != s.want {
				t.Errorf("%s, accept %v: reads\n%s\nwant\n%s\nxml %s", c.name, s.accept, got[c.at], s.want, bodyParagraph(mainXML(t, out), c.at))
			}
		}
		replaceSuite(c.name, op).Check(t, src)
	}
}
