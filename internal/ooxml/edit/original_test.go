package edit

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// TestOriginal: Original gives an element's input form, whatever the
// plan has changed in it since, resolving the prefixes declared above it;
// an element the plan made has none.
func TestOriginal(t *testing.T) {
	w, body := open(t)
	p := paras(body)[1]
	h := w.Target(docPart, "p2", []*tree.Node{p})
	jc := Path{W("pPr"), W("jc")}
	if err := h.SetAttr(jc, "w:val", "center"); err != nil {
		t.Fatal(err)
	}
	if err := h.Ensure(Path{W("pPr")}, W("keepNext")); err != nil {
		t.Fatal(err)
	}
	o, ok, err := h.OriginalBranch(0)
	if err != nil || !ok {
		t.Fatalf("original: %v %v", ok, err)
	}
	const want = `<w:p><w:pPr><w:jc w:val="left"/></w:pPr><w:r><w:t>two</w:t></w:r></w:p>`
	if got := string(o.Raw()); got != want {
		t.Errorf("original %s, want %s", got, want)
	}
	if !wNS.Is(o, "p") || o.Parent() != nil {
		t.Errorf("original is not a detached w:p: %s in %v", o.Name(), o.Parent())
	}
	if got := string(p.Bytes()); got == want {
		t.Errorf("the live element was not changed: %s", got)
	}
	if _, ok, err := w.Original(docPart, h.Find(Path{W("pPr"), W("keepNext")})); ok || err != nil {
		t.Errorf("a made element has an original: %v %v", ok, err)
	}
}
