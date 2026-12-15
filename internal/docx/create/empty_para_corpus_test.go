package create

import (
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
)

// emptyParaStyle is a block element of read's markup with a style and
// no content.
var emptyParaStyle = regexp.MustCompile(`<(p|h[1-6]) [^>]*style="([^"]*)"[^>]*></(?:p|h[1-6])>`)

// TestCreateEmptyTextParagraphCorpus (ruling B24): read of tdf131203.docx
// (no styles part; its empty paragraphs are a run with w:sz 20 and an
// empty w:t) shows no empty paragraph with font-size, its paragraphs
// with text keep font-size:10pt (their runs' stored size), and create
// does not refuse the markup for run CSS on an empty paragraph (it
// refuses it at html for the page fields of its footer, placeholders of
// content a new document cannot copy). Needs DOCX_CORPUS.
func TestCreateEmptyTextParagraphCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	doc, err := os.ReadFile(filepath.Join(dir, "ooxmlexport", "tdf131203.docx"))
	if err != nil {
		t.Fatal(err)
	}
	m := markupOf(t, doc)
	for _, e := range emptyParaStyle.FindAllStringSubmatch(m, -1) {
		if strings.Contains(e[2], "font-size") {
			t.Errorf("an empty paragraph shows run CSS: %s", e[0])
		}
	}
	if !strings.Contains(m, `style="font-size:10pt;text-align:left;"><b>G7</b></p>`) {
		t.Errorf("the first paragraph does not show its size:\n%s", m)
	}
	_, err = Build(m)
	var e *Error
	if !errors.As(err, &e) || e.Path != "html" || !strings.Contains(e.Msg, "placeholder") {
		t.Errorf("create: %v (%+v), want only the refusal of the footer's placeholders at html", err, e)
	}
}

// TestReadHiddenRunParagraph (ruling B24): a note paragraph (notes are
// rendered unsettled) whose one run is a deletion shows that run's size
// in the markup view, where the deletion is content, and no run CSS in
// the final view, where nothing of it shows.
func TestReadHiddenRunParagraph(t *testing.T) {
	doc := withPart(t, created(t, `<p>a<footnote>x</footnote></p>`), "word/footnotes.xml", func(x string) string {
		i, j := strings.Index(x, `<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/>`), strings.LastIndex(x, `</w:p></w:footnote>`)
		if i < 0 || j < i {
			t.Fatalf("no note paragraph in\n%s", x)
		}
		return x[:i] + `<w:del w:id="9" w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:rPr><w:sz w:val="40"/></w:rPr><w:delText>x</w:delText></w:r></w:del>` + x[j:]
	})
	for view, want := range map[string]string{
		"":      `style="font-size:20pt;"><del data-revision="9" data-author="a">x</del></p>`,
		"final": `<p id="00000001" data-style="FootnoteText"></p>`,
	} {
		r, err := read.Read(doc, "document", view, read.Options{Equation: math.OMMLToLaTeX})
		if err != nil {
			t.Fatal(err)
		}
		if m, _ := r.Object()["markup"].(string); !strings.Contains(m, want) {
			t.Errorf("view %q: no %s in\n%s", view, want, m)
		}
	}
}
