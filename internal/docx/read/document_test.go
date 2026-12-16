package read

import (
	"errors"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// latexStub converts any equation to one fixed LaTeX text.
func latexStub(*tree.Node) (string, bool, []math.Loss) { return "x^{2}<1", false, nil }

// TestRichDocument: in each view, the document read of the authored
// rich.docx shows its equation as LaTeX, gives its header paragraph an
// address and lists that paragraph in the selections after the body's,
// shows no core property where it has none, and notes the missing
// content types stream (docs/contract.md, sections 5 to 7 and 10).
func TestRichDocument(t *testing.T) {
	b := richDoc(t, false)
	for _, name := range []string{"", "final", "original"} {
		r, err := Read(b, "document", name, Options{Equation: latexStub})
		if err != nil {
			t.Fatal(err)
		}
		markup, _ := r.Value["markup"].(string)
		for _, want := range []string{`<p id="ABCDEF01">`, `/equation:1">x^{2}&lt;1</equation>`} {
			if !strings.Contains(markup, want) {
				t.Errorf("view %q: no %s in\n%s", name, want, markup)
			}
		}
		sel, _ := r.Value["selections"].(Object)
		pairs, _ := sel["paragraphs"].([]any)
		var inStory []bool
		for _, entry := range pairs {
			pair, _ := entry.([]any)
			if len(pair) != 2 {
				t.Fatalf("view %q: selection %v is not an address and its text", name, entry)
			}
			id, _ := pair[0].(string)
			inStory = append(inStory, id == "ABCDEF01")
		}
		if first := slices.Index(inStory, true); first < 1 || slices.Contains(inStory[first:], false) {
			t.Errorf("view %q: selections do not list the body's paragraphs, then the header's: %v", name, pairs)
		}
		if p, ok := r.Value["properties"].(Object); !ok || len(p) != 0 {
			t.Errorf("view %q: properties = %v, want {}", name, r.Value["properties"])
		}
		if !slices.ContainsFunc(r.Notes, func(n model.Note) bool { return n.At == "[Content_Types].xml" }) {
			t.Errorf("view %q: no note on the missing content types stream: %v", name, r.Notes)
		}
	}
}

// TestDocumentNeedsConverter: equations without a converter are an error,
// not silently dropped.
func TestDocumentNeedsConverter(t *testing.T) {
	_, err := Read(richDoc(t, false), "document", "", Options{})
	if !errors.Is(err, ErrNoEquation) {
		t.Fatalf("err = %v, want ErrNoEquation", err)
	}
	r, err := Read(docOnly(t, `<w:p><w:r><w:t>plain</w:t></w:r></w:p>`), "document", "", Options{})
	if err != nil {
		t.Fatalf("plain document: %v %+v", err, r)
	}
}

// TestSettledViews: the final view joins a paragraph whose mark is
// deleted into the next and keeps the next one's address; the original
// view drops an inserted paragraph that has nothing to join.
func TestSettledViews(t *testing.T) {
	b := docOnly(t, `<w:p w14:paraId="00000001"><w:pPr><w:rPr><w:del w:id="1" w:author="a"/></w:rPr></w:pPr><w:r><w:t>one</w:t></w:r></w:p>`+
		`<w:p w14:paraId="00000002"><w:r><w:t>two</w:t></w:r></w:p>`+
		`<w:p w14:paraId="00000003"><w:pPr><w:rPr><w:ins w:id="2" w:author="a"/></w:rPr></w:pPr><w:ins w:id="3" w:author="a"><w:r><w:t>new</w:t></w:r></w:ins></w:p>`+
		`<w:p w14:paraId="00000004"><w:r><w:t>end</w:t></w:r></w:p>`)
	for _, c := range []struct{ view, want string }{
		{"final", `<p id=\"00000002\">onetwo</p>\n<p id=\"00000003\">new</p>\n<p id=\"00000004\">end</p>`},
		{"original", `<p id=\"00000001\">one</p>\n<p id=\"00000002\">two</p>\n<p id=\"00000004\">end</p>`},
		{"", `<p id=\"00000001\" data-break-del=\"1\">one</p>`},
	} {
		r, err := Read(b, "document", c.view, Options{})
		if err != nil {
			t.Fatal(err)
		}
		got := encodeResult(t, r)
		if !strings.Contains(got, c.want) {
			t.Errorf("view %q: missing %s in\n%s", c.view, c.want, got)
		}
	}
}
