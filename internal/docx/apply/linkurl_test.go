package apply

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// linkTargetRows are the link targets of rulings F3, each with whether
// a plan may write it as a new target: http, https, mailto and tel;
// every other scheme and every target with no scheme (relative, drive
// or UNC path) is refused (owner decision 2026-12-15).
var linkTargetRows = []struct {
	target string
	ok     bool
}{
	{"https://a/", true},
	{"mailto:a@b", true},
	{"tel:1", true},
	{"javascript:x", false},
	{"data:x", false},
	{"file:///x", false},
	{"vbscript:x", false},
	{`C:\x`, false},
	{`\\srv\x`, false},
	{"../sibling.vsdx", false},
	{"sibling.docx", false},
}

// storedLinksDocx is a document whose paragraph 00000001 is plain text
// and whose paragraph 0000001N (N from 0) holds a hyperlink to row N of
// linkTargetRows through its own external relationship.
func storedLinksDocx(t *testing.T) string {
	t.Helper()
	body := `<w:p w14:paraId="00000001"><w:r><w:t>plain</w:t></w:r></w:p>`
	var rels []string
	for i, r := range linkTargetRows {
		id := "rIdL" + strconv.Itoa(i)
		body += `<w:p w14:paraId="` + linkParaID(i) + `"><w:r><w:t xml:space="preserve">See </w:t></w:r><w:hyperlink xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="` + id + `"><w:r><w:t>link</w:t></w:r></w:hyperlink></w:p>`
		rels = append(rels, `<Relationship Id="`+id+`" Type="`+ctypes.RelHyperlink+`" Target="`+xmlscan.EscapeAttr(r.target, '"')+`" TargetMode="External"/>`)
	}
	return runPropsDocx(t, body, runPropsStyles, rels...)
}

// linkParaID is the paragraph id storedLinksDocx gives row i.
func linkParaID(i int) string {
	return "000000" + strings.ToUpper(strconv.FormatInt(int64(0x10+i), 16))
}

// linkOutcome applies specs (direct mode) to path through review and
// commit as an agent does, returning the refusal's code and path ("" for
// none) and the parts a commit wrote.
func linkOutcome(t *testing.T, path string, specs ...ops.Spec) (code, at string, parts []string) {
	t.Helper()
	text := planOf(t, path, "direct", specs...)
	r, err := runText(path, text, Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome == Previewed {
		if r, err = runText(path, text, Options{Commit: r.PreviewKey, Now: "2026-01-01T00:00:00Z", View: viewOpt}); err != nil {
			t.Fatal(err)
		}
	}
	if r.Outcome == Rejected {
		return r.Diagnostic.Code, r.Diagnostic.Path, nil
	}
	return "", "", r.Parts
}

// TestLinkTargetsNew: a new link (paragraph.replace of a paragraph
// without one, paragraph.insert) is written for http, https, mailto and
// tel, and refused for every other scheme, a target with no scheme and a
// control character, invalid_operation at the html (rulings F3). An
// internal link (#name) stays allowed.
func TestLinkTargetsNew(t *testing.T) {
	rows := append(linkTargetRows[:len(linkTargetRows):len(linkTargetRows)], []struct {
		target string
		ok     bool
	}{{"https://a/\u0085b", false}, {"#_Toc1", true}}...)
	for _, r := range rows {
		a := `<a href="` + xmlscan.EscapeAttr(r.target, '"') + `">x</a>`
		for _, c := range []struct {
			spec ops.Spec
			path string
		}{
			{&ops.ReplaceParagraph{At: "00000001", HTML: `<p>` + a + `</p>`}, "ops[0].html"},
			{&ops.InsertParagraph{At: "00000001", Position: "after", HTML: ops.ParagraphContent{Items: []string{a}}}, "ops[0].html"},
		} {
			path := storedLinksDocx(t)
			code, at, _ := linkOutcome(t, path, c.spec)
			switch {
			case r.ok && code != "":
				t.Errorf("%T %q refused: %s at %s", c.spec, r.target, code, at)
			case !r.ok && (code != "invalid_operation" || !strings.HasPrefix(at, c.path)):
				t.Errorf("%T %q: got %q at %q, want invalid_operation at %s", c.spec, r.target, code, at, c.path)
			}
		}
	}
}

// TestLinkTargetsStored: a link whose stored target is outside the list
// reads with the target as stored (data-href, since href is not one a
// plan may write), and its paragraph sent back unchanged writes nothing
// and with its text changed keeps the link (rulings R4).
func TestLinkTargetsStored(t *testing.T) {
	path := storedLinksDocx(t)
	m, err := markupOf(mustRead(t, path))
	if err != nil {
		t.Fatal(err)
	}
	_, els := paragraphElements(m)
	var back []ops.Spec
	for i, r := range linkTargetRows {
		el := els[linkParaID(i)]
		q := xmlscan.EscapeAttr(r.target, '"')
		want := `href="` + q + `"`
		if !r.ok {
			want = `href="#" data-href="` + q + `"`
		}
		if !strings.Contains(el, want) {
			t.Errorf("%q reads %s, want %s", r.target, el, want)
		}
		back = append(back, &ops.ReplaceParagraph{At: ops.ParagraphAddress(linkParaID(i)), HTML: el})
	}
	if code, at, parts := linkOutcome(t, path, back...); code != "" || len(parts) != 0 {
		t.Errorf("send-back: %s at %s, wrote %v", code, at, parts)
	}
	for i, r := range linkTargetRows {
		el := strings.Replace(els[linkParaID(i)], ">link<", ">edited<", 1)
		if code, at, _ := linkOutcome(t, path, &ops.ReplaceParagraph{At: ops.ParagraphAddress(linkParaID(i)), HTML: el}); code != "" {
			t.Errorf("%q with new text: %s at %s", r.target, code, at)
		}
		after, err := markupOf(mustRead(t, path))
		if err != nil {
			t.Fatal(err)
		}
		if _, now := paragraphElements(after); now[linkParaID(i)] != el {
			t.Errorf("%q: reads back %s, want %s", r.target, now[linkParaID(i)], el)
		}
	}
}
