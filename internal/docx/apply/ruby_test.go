package apply

import (
	stdhtml "html"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// rubyElement is a ruby (furigana) as Word stores it, inside a run: its
// properties, the annotation かん and the base text 漢.
const rubyElement = `<w:ruby><w:rubyPr><w:rubyAlign w:val="distributeSpace"/><w:hps w:val="10"/><w:hpsRaise w:val="18"/>` +
	`<w:hpsBaseText w:val="21"/><w:lid w:val="ja-JP"/></w:rubyPr><w:rt><w:r><w:rPr><w:sz w:val="10"/></w:rPr><w:t>かん</w:t></w:r></w:rt>` +
	`<w:rubyBase><w:r><w:t>漢</w:t></w:r></w:rubyBase></w:ruby>`

// rubyBody is a paragraph with a run-level ruby between text, and a
// plain one.
const rubyBody = `<w:p w14:paraId="0000000A"><w:r><w:t xml:space="preserve">Hello </w:t></w:r><w:r>` + rubyElement + `</w:r>` +
	`<w:r><w:t xml:space="preserve"> world.</w:t></w:r></w:p><w:p w14:paraId="0000000B"><w:r><w:t>plain</w:t></w:r></w:p>`

var tags = regexp.MustCompile(`<[^>]*>`)

// markupText is the text of a paragraph's markup: its tags dropped and
// its character references decoded.
func markupText(m string) string {
	return stdhtml.UnescapeString(tags.ReplaceAllString(m, ""))
}

// findText is the text find shows for paragraph id of path.
func findText(t *testing.T, path, id string) string {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own file
	if err != nil {
		t.Fatal(err)
	}
	res, err := read.Find(b, "", false, "markup", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	ms, _ := res.Value["matches"].([]any)
	for _, m := range ms {
		if o, ok := m.(read.Object); ok && o["id"] == id {
			s, _ := o["text"].(string)
			return s
		}
	}
	t.Fatalf("find shows no paragraph %s", id)
	return ""
}

// deleted is a tracked deletion in document XML.
var deleted = regexp.MustCompile(`<w:del\b[^>]*>.*?</w:del>`)

// checkSentBack checks that paragraph id of a document with body reads
// as text with want in its markup, that find shows the same text, and
// that read's markup sent back (paragraph.replace) obeys the change-mode
// law, keeps kept once byte for byte in either mode (outside tracked
// deletions) and reads the same in the final view. (Tracked, this base
// still revises unchanged text; paragraph.replace's unit comparison
// makes that a no-op.)
func checkSentBack(t *testing.T, body, id, text, want, kept string) string {
	t.Helper()
	in := writeDocx(t, body)
	m := paragraphMarkup(t, in, []string{id})[id]
	if !strings.Contains(m, want) {
		t.Errorf("read shows %s, want %s in it", m, want)
	}
	if got := markupText(m); got != text {
		t.Errorf("read's text %q, want %q", got, text)
	}
	if got := findText(t, in, id); got != text {
		t.Errorf("find's text %q, want %q", got, text)
	}
	same := replaceOp(id, m)
	replaceSuite(id+" as read", same).Check(t, in)
	for _, mode := range []string{laws.Direct, laws.Track} {
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(laws.Private(t, in), out, mode, same); err != nil {
			t.Errorf("%s: read's markup sent back: %v", mode, err)
			continue
		}
		if n := strings.Count(deleted.ReplaceAllString(mainXML(t, out), ""), kept); n != 1 {
			t.Errorf("%s: %s kept %d times:\n%s", mode, kept, n, mainXML(t, out))
		}
		if got := finalMarkup(t, out, id); got != m {
			t.Errorf("%s: sent back, read shows\n%s\nwant\n%s", mode, got, m)
		}
	}
	return m
}

// finalMarkup is the markup read shows for paragraph id of path in the
// final view.
func finalMarkup(t *testing.T, path, id string) string {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own file
	if err != nil {
		t.Fatal(err)
	}
	res, err := read.Read(b, "document", "final", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	markup, _ := res.Object()["markup"].(string)
	return regexp.MustCompile(`<p id="` + regexp.QuoteMeta(id) + `"[^>]*>.*?</p>`).FindString(markup)
}

// TestRubyInRun: a ruby inside a run (where Word puts it) is a
// placeholder read shows with its annotation and base text, as find
// does; sent back it stays byte for byte, its text cannot be edited
// through html, and the text around it can.
func TestRubyInRun(t *testing.T) {
	m := checkSentBack(t, rubyBody, "0000000A", "Hello かん漢 world.",
		`<span data-ref="0000000A/opaque:1" data-kind="ruby"><span style="font-size:5pt;">かん</span>漢</span>`, rubyElement)
	in := writeDocx(t, rubyBody)
	out := filepath.Join(t.TempDir(), "out.docx")
	edited := strings.Replace(strings.Replace(m, "Hello", "Hi", 1), "world", "there", 1)
	if err := runPlan(in, out, laws.Direct, replaceOp("0000000A", edited)); err != nil {
		t.Fatalf("text around the ruby: %v", err)
	}
	if got := findText(t, out, "0000000A"); got != "Hi かん漢 there." || strings.Count(mainXML(t, out), rubyElement) != 1 {
		t.Errorf("text around the ruby: find %q\n%s", got, mainXML(t, out))
	}
	err := runPlan(in, out, laws.Direct, replaceOp("0000000A", strings.Replace(m, "かん", "かな", 1)))
	if r, ok := err.(refusal); !ok || r.d.Code != "invalid_operation" || r.d.Path != "ops[0].html" {
		t.Errorf("edited ruby text: %v, want invalid_operation at ops[0].html", err)
	}
}
