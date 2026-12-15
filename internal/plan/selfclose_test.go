package plan

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// selfClosePart is the one XML part of the package selfClosePkg builds.
const selfClosePart = "/x.xml"

// selfClosePkg returns an in-memory package whose part /x.xml is body:
// toyUnits treats its spTree and spTree's element children as units.
func selfClosePkg(t *testing.T, body string) *opc.Package {
	t.Helper()
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>`},
		opc.ZipMember{Name: "x.xml", Body: body},
	)
	if err != nil {
		t.Fatal(err)
	}
	pkg, err := opc.OpenBytes(b, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	return pkg
}

// spTreeOf returns the spTree element of the package's part.
func spTreeOf(t *testing.T, pkg *opc.Package) *tree.Node {
	t.Helper()
	pt, err := pkg.Part(selfClosePart)
	if err != nil {
		t.Fatal(err)
	}
	doc, err := pt.Tree()
	if err != nil {
		t.Fatal(err)
	}
	for _, e := range doc.Root().Elements() {
		if e.Local() == "spTree" {
			return e
		}
	}
	t.Fatal("no spTree")
	return nil
}

// TestContainerSelfClosedToOpen holds a declared container written in
// the empty-element form that gets its first child unit: the change of
// form alone is not a change of its own content, but any change to its
// start tag in the same move is.
func TestContainerSelfClosedToOpen(t *testing.T) {
	const root = `<r xmlns="urn:x">`
	for _, c := range []struct {
		name, spTree string
		edit         func(st *tree.Node) error
		ok           bool
	}{
		{"self-closed gets a child", `<spTree a="1"/>`, nil, true},
		{"self-closed with space gets a child", `<spTree a="1" />`, nil, true},
		{"attribute changed in the same move", `<spTree a="1"/>`, func(st *tree.Node) error { return st.SetAttr("a", "2") }, false},
		{"attribute added", `<spTree a="1"/>`, func(st *tree.Node) error { return st.SetAttr("b", "1") }, false},
		{"namespace declaration added", `<spTree a="1"/>`, func(st *tree.Node) error { return st.SetAttr("xmlns:q", "urn:q") }, false},
	} {
		t.Run(c.name, func(t *testing.T) {
			pkg := selfClosePkg(t, root+c.spTree+`</r>`)
			st := spTreeOf(t, pkg)
			ws := NewWriteSet()
			ws.DeclarePart(selfClosePart)
			ws.DeclareContainer(selfClosePart, st)
			sp, err := tree.NewElement("urn:x", "", "sp")
			if err != nil {
				t.Fatal(err)
			}
			if err := st.AppendChild(sp); err != nil {
				t.Fatal(err)
			}
			if c.edit != nil {
				if err := c.edit(st); err != nil {
					t.Fatal(err)
				}
			}
			err = Verify(pkg, ws, toyUnits{})
			if c.ok && err != nil {
				t.Fatalf("Verify: %v", err)
			}
			if !c.ok && !errors.Is(err, ErrUndeclared) {
				t.Fatalf("Verify: %v, want ErrUndeclared", err)
			}
		})
	}
}

// TestSameTagButForm holds the start-tag comparison of a declared
// container: equal when the two differ only in the empty-element and
// open forms of the same tag, either way round.
func TestSameTagButForm(t *testing.T) {
	for _, c := range []struct {
		name, orig, cur string
		want            bool
	}{
		{"identical open", `<X a="1">`, `<X a="1">`, true},
		{"identical empty", `<X a="1"/>`, `<X a="1"/>`, true},
		{"self-closed to open", `<X a="1"/>`, `<X a="1">`, true},
		{"open to self-closed", `<X a="1">`, `<X a="1"/>`, true},
		{"trailing space kept", `<X a="1" />`, `<X a="1" >`, true},
		{"trailing space lost", `<X a="1" />`, `<X a="1">`, false},
		{"attribute changed", `<X a="1"/>`, `<X a="2">`, false},
		{"attribute added", `<X a="1"/>`, `<X a="1" b="1">`, false},
		{"namespace declaration added", `<X a="1"/>`, `<X a="1" xmlns:q="urn:q">`, false},
		{"quote changed", `<X a="1"/>`, `<X a='1'>`, false},
		{"name changed", `<X/>`, `<Y>`, false},
	} {
		t.Run(c.name, func(t *testing.T) {
			ost, oe := openForm([]byte(c.orig))
			cs, ce := openForm([]byte(c.cur))
			if got := string(ost)+string(oe) == string(cs)+string(ce); got != c.want {
				t.Fatalf("openForm(%q) == openForm(%q): %v, want %v", c.orig, c.cur, got, c.want)
			}
		})
	}
}
