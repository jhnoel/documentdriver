package html

import (
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/htmlx"
)

// emptyParaFaults lists each block element of agent markup m (read's
// markup) that the empty-paragraph check of the HTML input refuses:
// run CSS on a paragraph whose content holds nothing (checkEmptyRunCSS,
// over the same lowering create and the paragraph operations use). A
// paragraph whose content does not lower here (a placeholder or a list
// it needs its context for) is skipped, its count returned.
func emptyParaFaults(t *testing.T, m string) (faults []string, skipped int) {
	t.Helper()
	root, err := parseHTML(m, true)
	if err != nil {
		t.Fatalf("read's markup does not parse: %v", err)
	}
	var walk func(n *htmlx.Node)
	walk = func(n *htmlx.Node) {
		for _, k := range n.Kids {
			walk(k)
		}
		if !isParagraphTag(n.Tag) {
			return
		}
		css, ok := n.Attr("style")
		if !ok {
			return
		}
		decls, err := Declarations(css)
		if err != nil {
			skipped++
			return
		}
		// A paragraph lowers as create takes it, else as a paragraph
		// operation does (read's image addresses are placeholders there).
		body, err := (&lower{document: true, eq: math.LaTeXToOMML}).children(n, true)
		if err != nil {
			body, err = (&lower{eq: math.LaTeXToOMML}).children(n, true)
		}
		if err != nil {
			t.Logf("SKIP %s: %v", t.Name(), err)
			skipped++
			return
		}
		if err := checkEmptyRunCSS(decls, body); err != nil {
			id, _ := n.Attr("id")
			faults = append(faults, "<"+n.Tag+` id="`+id+`" style="`+css+`">: `+err.Error())
		}
	}
	walk(root)
	return faults, skipped
}

// TestReadEmptyParagraphsCorpus (rulings B24, B17 addendum) ties read
// and the HTML input together: every block element read writes, in each
// view, passes the input's empty-paragraph check, so a paragraph read
// shows with no content carries no run CSS from any source (an empty
// run, the paragraph mark, the document defaults). Needs DOCX_CORPUS.
func TestReadEmptyParagraphsCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	var paths []string
	err := filepath.WalkDir(dir, func(p string, d fs.DirEntry, err error) error {
		if err == nil && !d.IsDir() && strings.HasSuffix(strings.ToLower(p), ".docx") {
			paths = append(paths, p)
		}
		return err
	})
	if err != nil {
		t.Fatal(err)
	}
	type tally struct{ read, skipped int }
	results := corpustest.Run(t, corpustest.Files(paths, dir), func(t *testing.T, f corpustest.File, n *tally) {
		b, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		d, err := model.OpenDocument(b)
		if err != nil {
			return // read refuses it too
		}
		for _, v := range []view.View{view.Markup, view.Final, view.Original} {
			r, err := view.RenderAgent(d, v, view.Options{Equation: math.OMMLToLaTeX, SectionInventory: true})
			if err != nil {
				continue // read refuses it too
			}
			n.read++
			faults, skipped := emptyParaFaults(t, r.HTML)
			n.skipped += skipped
			for _, fault := range faults {
				t.Errorf("view %d: %s", v, fault)
			}
		}
	})
	var sum tally
	for _, r := range results {
		sum.read += r.Value.read
		sum.skipped += r.Value.skipped
	}
	t.Logf("%d renderings checked, %d paragraphs skipped (content that lowers only in context)", sum.read, sum.skipped)
	if sum.read == 0 && !corpustest.Sharded() {
		t.Error("no corpus document was read")
	}
}

// TestFieldPlaceholderIsContent (ruling B17 addendum): a field read shows
// as a placeholder counts as content for the empty-paragraph check, as
// read counts a field's result runs: run CSS beside it is accepted.
func TestFieldPlaceholderIsContent(t *testing.T) {
	for _, in := range []string{
		`<p style="font-size:14pt"><opaque data-ref="0A1B2C3D/opaque:1" data-kind="field"></opaque></p>`,
		`<p style="font-size:14pt"><span data-field="PAGE" data-ref="0A1B2C3D/opaque:1">3</span></p>`,
	} {
		if _, err := ParseFragment(in, nil); err != nil {
			t.Errorf("%s: %v", in, err)
		}
	}
}
