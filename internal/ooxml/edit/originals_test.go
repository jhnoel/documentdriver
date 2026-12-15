package edit

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// originalsDoc has a paragraph whose attributes and property element are
// written in forms a codec would not choose (single quotes, a character
// reference, extra spacing).
const originalsDoc = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" +
	`<w:document xmlns:w="` + wURI + `"><w:body>` +
	`<w:p w:rsidR='00A1'  w:rsidP="&#x30;0B2"><w:pPr><w:jc  w:val='left'/></w:pPr><w:r><w:t>one</w:t></w:r></w:p>` +
	`<w:sectPr/></w:body></w:document>`

// openOriginals returns a workspace over originalsDoc, its document and
// a target handle on its paragraph.
func openOriginals(t *testing.T) (*Workspace, *tree.Document, *Handle) {
	t.Helper()
	w, p := openDoc(t, originalsDoc)
	doc, err := w.Tree(docPart)
	if err != nil {
		t.Fatal(err)
	}
	return w, doc, w.Target(docPart, "p1", []*tree.Node{p})
}

// TestRestoreAttrPutsInputBack: a value written and then written back as
// the value the input held is restored to the input's bytes through the
// handle, on the branch element and inside its content, and Verify holds
// the result to the write set.
func TestRestoreAttrPutsInputBack(t *testing.T) {
	w, doc, h := openOriginals(t)
	p := h.Elem(0)
	jc := h.Find(Path{W("pPr"), W("jc")})
	for _, c := range []struct {
		n           *tree.Node
		qname, orig string
	}{{p, "w:rsidR", "00A1"}, {p, "w:rsidP", "00B2"}, {jc, "w:val", "left"}} {
		if err := c.n.SetAttr(c.qname, "FFFF"); err != nil {
			t.Fatal(err)
		}
		got, ok := h.OriginalAttr(c.n, c.qname)
		if !ok || got != c.orig {
			t.Fatalf("OriginalAttr(%s) = %q, %v; want %q", c.qname, got, ok, c.orig)
		}
		if err := h.RestoreAttr(c.n, c.qname); err != nil {
			t.Fatal(err)
		}
	}
	if got := string(doc.Bytes()); got != originalsDoc {
		t.Fatalf("not the input's bytes:\n%s", got)
	}
	if err := w.Verify(); err != nil {
		t.Fatal(err)
	}
}

// TestRestoreAttrRefuses: an element the plan made has no original, and
// an element outside the handle is not the handle's to restore.
func TestRestoreAttrRefuses(t *testing.T) {
	_, doc, h := openOriginals(t)
	if err := h.Ensure(Path{W("pPr")}, W("keepNext")); err != nil {
		t.Fatal(err)
	}
	made := h.Find(Path{W("pPr"), W("keepNext")})
	if err := h.RestoreAttr(made, "w:val"); !errors.Is(err, ErrNotInput) {
		t.Errorf("RestoreAttr on a made element: %v", err)
	}
	if _, ok := h.OriginalAttr(made, "w:val"); ok {
		t.Error("a made element has an original attribute")
	}
	sect := doc.Root().Elements()[0].Elements()[1]
	if err := h.RestoreAttr(sect, "w:val"); !errors.Is(err, ErrOutside) {
		t.Errorf("RestoreAttr outside the handle: %v", err)
	}
	if _, ok := h.Original(made); ok {
		t.Error("a made element has an original")
	}
	if _, err := h.Restore(made); !errors.Is(err, ErrNotInput) {
		t.Errorf("Restore of a made element: %v", err)
	}
}

// TestOriginalAndRestore: the original of an input element is its input
// bytes whatever the plan did inside it; the original of an element that
// replaced one of the input is that element's; Restore puts those bytes
// back, so the part reads as the input's.
func TestOriginalAndRestore(t *testing.T) {
	const inputPPr = `<w:pPr><w:jc  w:val='left'/></w:pPr>`
	for _, c := range []struct {
		name   string
		change func(t *testing.T, h *Handle) *tree.Node // returns the element to restore
	}{
		{"unchanged", func(_ *testing.T, h *Handle) *tree.Node { return h.Find(Path{W("pPr")}) }},
		{"content changed", func(t *testing.T, h *Handle) *tree.Node {
			if err := h.Ensure(Path{W("pPr")}, W("keepNext")); err != nil {
				t.Fatal(err)
			}
			if err := h.SetAttr(Path{W("pPr"), W("jc")}, "w:val", "center"); err != nil {
				t.Fatal(err)
			}
			return h.Find(Path{W("pPr")})
		}},
		{"replaced twice", func(t *testing.T, h *Handle) *tree.Node {
			n := h.Find(Path{W("pPr")})
			for range 2 {
				var err error
				if n, err = h.ReplaceWithNew(n, W("pPr")); err != nil {
					t.Fatal(err)
				}
			}
			return n
		}},
	} {
		w, doc, h := openOriginals(t)
		n := c.change(t, h)
		if got, ok := h.Original(n); !ok || got != inputPPr {
			t.Fatalf("%s: Original = %q, %v", c.name, got, ok)
		}
		r, err := h.Restore(n)
		if err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		if c.name == "unchanged" && r != n {
			t.Errorf("%s: Restore replaced an unchanged element", c.name)
		}
		if got := string(doc.Bytes()); got != originalsDoc {
			t.Errorf("%s: not the input's bytes:\n%s", c.name, got)
		}
		if err := w.Verify(); err != nil {
			t.Errorf("%s: %v", c.name, err)
		}
	}
}
