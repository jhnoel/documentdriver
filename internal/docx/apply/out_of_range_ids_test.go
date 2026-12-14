package apply

import (
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// outOfRangeBody is a body whose stored w14:paraIds are eight hex digits
// outside ECMA-376's range (00000000, and 80000000 and above) beside one
// in range: read shows each stored value as the paragraph's address.
const outOfRangeBody = `<w:p w14:paraId="ABCDEF01"><w:r><w:t>one</w:t></w:r></w:p>` +
	`<w:p w14:paraId="80000000"><w:r><w:t>two</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000000B"><w:r><w:t>three</w:t></w:r></w:p>` +
	`<w:p w14:paraId="ffffffff"><w:r><w:t>four</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000000"><w:r><w:t>five</w:t></w:r></w:p>`

// readParagraphs returns the id and the whole <p ...>...</p> markup of
// every body paragraph read shows for the document at path.
func readParagraphs(t *testing.T, path string) (ids, markup []string) {
	t.Helper()
	res, err := read.Read(mustRead(t, path), "document", "", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	s, ok := res.Object()["markup"].(string)
	if !ok {
		t.Fatalf("read has no markup: %v", res.Object())
	}
	for _, m := range regexp.MustCompile(`<p id="([^"]+)"[^>]*>.*?</p>`).FindAllStringSubmatch(s, -1) {
		ids = append(ids, m[1])
		markup = append(markup, m[0])
	}
	return ids, markup
}

// TestOutOfRangeParagraphIDs: a stored w14:paraId of eight hex digits
// outside 00000001..7FFFFFFF is the paragraph's address in read
// (contract §6), so a plan takes it (§7: read never writes markup apply
// refuses). Each address read shows formats exactly its paragraph, the
// stored ids are not rewritten, and paragraph.replace with read's own
// markup (its id attribute included) replaces the paragraph.
func TestOutOfRangeParagraphIDs(t *testing.T) {
	in := writeDocx(t, outOfRangeBody)
	ids, markup := readParagraphs(t, in)
	if got := strings.Join(ids, " "); got != "ABCDEF01 80000000 0000000B FFFFFFFF 00000000" {
		t.Fatalf("read shows %s", got)
	}
	for k, id := range ids {
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(laws.Private(t, in), out, laws.Direct, `[{"op":"paragraph.format","at":"`+id+`","alignment":"center"}]`); err != nil {
			t.Errorf("paragraph.format %s: %v", id, err)
			continue
		}
		d, err := model.OpenDocument(mustRead(t, out))
		if err != nil {
			t.Fatal(err)
		}
		for i, p := range model.ParagraphsIn(d.XML.Body()) {
			b := string(p.Node.Bytes())
			if centred := strings.Contains(b, `<w:jc w:val="center"/>`); centred != (i == k) {
				t.Errorf("%s: paragraph %d centred %v", id, i+1, centred)
			}
		}
		if got, _ := readParagraphs(t, out); strings.Join(got, " ") != strings.Join(ids, " ") {
			t.Errorf("%s: after the save read shows %v", id, got)
		}
	}
	for k, id := range ids {
		html := strings.Replace(markup[k], ">"+[]string{"one", "two", "three", "four", "five"}[k]+"<", ">changed<", 1)
		out := filepath.Join(t.TempDir(), "out.docx")
		for _, mode := range []string{laws.Direct, laws.Track} {
			if err := runPlan(laws.Private(t, in), out, mode, `[{"op":"paragraph.replace","at":"`+id+`","html":`+jsonString(html)+`}]`); err != nil {
				t.Errorf("paragraph.replace %s (%s) with %s: %v", id, mode, html, err)
			}
		}
	}
}
