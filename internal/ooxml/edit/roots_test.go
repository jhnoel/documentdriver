package edit

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

const (
	mcURI  = "http://schemas.openxmlformats.org/markup-compatibility/2006"
	relURI = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
	w15URI = "http://schemas.microsoft.com/office/word/2012/wordml"
	w16URI = "http://schemas.microsoft.com/office/word/2018/wordml"
)

// openRoot returns a workspace over a document whose root element is
// `<w:document xmlns:w="..."` + attrs + `>` with one paragraph, and the
// paragraph.
func openRoot(t *testing.T, attrs string) (*Workspace, *tree.Node) {
	t.Helper()
	return openRootBody(t, attrs, `<w:p><w:r><w:t>one</w:t></w:r></w:p>`)
}

// openRootBody is openRoot with body before the w:sectPr instead of the
// one paragraph; it returns the body's first paragraph.
func openRootBody(t *testing.T, attrs, body string) (*Workspace, *tree.Node) {
	t.Helper()
	return openDoc(t, `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>`+"\n"+
		`<w:document xmlns:w="`+wURI+`"`+attrs+`><w:body>`+body+`<w:sectPr/></w:body></w:document>`)
}

// openDoc returns a workspace over a package whose main part is document,
// and the document's first paragraph.
func openDoc(t *testing.T, document string) (*Workspace, *tree.Node) {
	t.Helper()
	pkg, err := opc.Open(docxWith(t, document))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { pkg.Close() })
	w := New(pkg, wml)
	doc, err := w.Tree(docPart)
	if err != nil {
		t.Fatal(err)
	}
	return w, paras(doc.Root().Elements()[0])[0]
}

// TestDropUnusedRootNamespaces: what EnsureRootNamespace added to a
// root and nothing uses at the end is taken back to the input's bytes;
// what is still used, and everything the input had, stays. Each row is
// the input root's attributes, the plan's steps, and the root's start
// tag after the drop ("" for the input's own, and then the whole part
// must be the input's bytes).
func TestDropUnusedRootNamespaces(t *testing.T) {
	ensure := func(prefix, uri string, ign bool) func(*Workspace, *tree.Node) error {
		return func(w *Workspace, _ *tree.Node) error { return w.EnsureRootNamespace(docPart, prefix, uri, ign) }
	}
	set := func(qname, v string) func(*Workspace, *tree.Node) error {
		return func(_ *Workspace, p *tree.Node) error { return p.SetAttr(qname, v) }
	}
	unset := func(qname string) func(*Workspace, *tree.Node) error {
		return func(_ *Workspace, p *tree.Node) error { p.RemoveAttr(qname); return nil }
	}
	type step = func(*Workspace, *tree.Node) error
	const (
		declW14 = ` xmlns:w14="` + w14 + `"`
		declMC  = ` xmlns:mc="` + mcURI + `"`
		declW15 = ` xmlns:w15="` + w15URI + `"`
	)
	const (
		paraW14   = `<w:p w14:paraId="1"><w:r><w:t>one</w:t></w:r></w:p>`
		localMC   = `<w:p><mc:AlternateContent xmlns:mc="` + mcURI + `"><mc:Fallback/></mc:AlternateContent></w:p>`
		localRels = `<w:p xmlns:r="` + relURI + `"><w:r r:id="rId1"/></w:p>`
	)
	for _, c := range []struct {
		name  string
		attrs string
		steps []step
		want  string
		body  string
	}{
		{"w14 and a new list, unused", "", []step{ensure("w14", w14, true)}, "", ""},
		{"w14 used then removed", "", []step{ensure("w14", w14, true), set("w14:paraId", "1"), unset("w14:paraId")}, "", ""},
		{"w14 still used", "", []step{ensure("w14", w14, true), set("w14:paraId", "1")},
			`<w:document xmlns:w="` + wURI + `"` + declW14 + declMC + ` mc:Ignorable="w14">`, ""},
		{"appended to the input's list", declMC + declW15 + ` mc:Ignorable="w15  w15"`, []step{ensure("w14", w14, true)}, "", ""},
		{"one of two kept", declMC + declW15 + ` mc:Ignorable="w15"`,
			[]step{ensure("w14", w14, true), ensure("w16", w16URI, true), set("w16:x", "1")},
			`<w:document xmlns:w="` + wURI + `"` + declMC + declW15 + ` mc:Ignorable="w15 w16" xmlns:w16="` + w16URI + `">`, ""},
		{"input declares w14, unused", declW14 + declMC + ` mc:Ignorable="w14"`, []step{ensure("w14", w14, true)}, "", ""},
		{"input declaration, plan's list entry", declW14, []step{ensure("w14", w14, true)}, "", ""},
		{"mc bound to another prefix", ` xmlns:ve="` + mcURI + `"`, []step{ensure("w14", w14, true)}, "", ""},
		{"relationships declared, unused", "", []step{ensure("r", relURI, false)}, "", ""},
		{"relationships used", "", []step{ensure("r", relURI, false), set("r:id", "rId1")},
			`<w:document xmlns:w="` + wURI + `" xmlns:r="` + relURI + `">`, ""},
		{"used by an mc Requires list", "", []step{ensure("w14", w14, true), ensure("mc", mcURI, false), set("mc:Requires", "w14")},
			`<w:document xmlns:w="` + wURI + `"` + declW14 + declMC + ` mc:Ignorable="w14">`, ""},
		{"made twice, unused", "", []step{ensure("w14", w14, true), ensure("w14", w14, true)}, "", ""},
		{"input uses w14 without a list", declW14, []step{ensure("w14", w14, true)}, "", paraW14},
		{"input attribute kept on a changed element", declW14, []step{ensure("w14", w14, true), set("w:rsidR", "00A1")},
			`<w:document xmlns:w="` + wURI + `"` + declW14 + `>`, paraW14},
		{"input attribute changed", declW14, []step{ensure("w14", w14, true), set("w14:paraId", "2")},
			`<w:document xmlns:w="` + wURI + `"` + declW14 + declMC + ` mc:Ignorable="w14">`, paraW14},
		{"mc declared below the root", declW14, []step{ensure("w14", w14, true)}, "", localMC},
		{"relationships declared below the root", "", []step{ensure("r", relURI, false)}, "", localRels},
	} {
		body := c.body
		if body == "" {
			body = `<w:p><w:r><w:t>one</w:t></w:r></w:p>`
		}
		w, p := openRootBody(t, c.attrs, body)
		doc, err := w.Tree(docPart)
		if err != nil {
			t.Fatal(err)
		}
		input := string(doc.Root().StartTag())
		for _, s := range c.steps {
			if err := s(w, p); err != nil {
				t.Fatalf("%s: %v", c.name, err)
			}
		}
		if err := w.DropUnusedRootNamespaces(); err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		want := c.want
		if want == "" {
			want = input
		}
		if got := string(doc.Root().StartTag()); got != want {
			t.Errorf("%s:\n got %s\nwant %s", c.name, got, want)
		}
		if c.want == "" && string(doc.Bytes()) != doc.OriginalString() {
			t.Errorf("%s: the part is not the input's bytes", c.name)
		}
	}
}

// TestDropUnusedRootNamespacesAgain: a declaration taken back is made
// again by a later EnsureRootNamespace (a format's id repairs after the
// drop) and recorded again.
func TestDropUnusedRootNamespacesAgain(t *testing.T) {
	w, p := openRoot(t, "")
	for range 2 {
		if err := w.EnsureRootNamespace(docPart, "w14", w14, true); err != nil {
			t.Fatal(err)
		}
		if err := w.DropUnusedRootNamespaces(); err != nil {
			t.Fatal(err)
		}
	}
	if err := w.EnsureRootNamespace(docPart, "w14", w14, true); err != nil {
		t.Fatal(err)
	}
	if err := w.Repair(docPart, p, "w14:paraId", "1234ABCD"); err != nil {
		t.Fatal(err)
	}
	if err := w.DropUnusedRootNamespaces(); err != nil {
		t.Fatal(err)
	}
	doc, err := w.Tree(docPart)
	if err != nil {
		t.Fatal(err)
	}
	if got, want := string(doc.Root().StartTag()), `<w:document xmlns:w="`+wURI+`" xmlns:w14="`+w14+`" xmlns:mc="`+mcURI+`" mc:Ignorable="w14">`; got != want {
		t.Fatalf("got %s\nwant %s", got, want)
	}
	if err := w.Verify(); err != nil {
		t.Fatal(err)
	}
}
