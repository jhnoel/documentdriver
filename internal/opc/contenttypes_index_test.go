package opc

import (
	"strings"
	"testing"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// ctFixture is a content types stream with a duplicate Override (the
// first wins), Defaults in mixed case and a non-ASCII extension, and an
// element in another namespace that must be ignored.
const ctFixture = `<?xml version="1.0" encoding="UTF-8"?>` +
	`<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types" xmlns:o="urn:other">` +
	`<Default Extension="XML" ContentType="t/xml"/>` +
	`<Default Extension="rels" ContentType="t/rels"/>` +
	`<Default Extension="ÄBC" ContentType="t/abc"/>` +
	`<Default Extension="xml" ContentType="t/second-xml"/>` +
	`<o:Override PartName="/b.bin" ContentType="t/foreign"/>` +
	`<Override PartName="/A.xml" ContentType="t/a"/>` +
	`<Override PartName="/a.XML" ContentType="t/a-dup"/>` +
	`<Override PartName="/c.xml" ContentType="t/c"/>` +
	`</Types>`

// ctNames are the names every check looks up: overridden, duplicated,
// Default-typed, case-varied, untyped and the names the edits introduce.
var ctNames = []string{"/A.xml", "/a.xml", "a.xml", "/c.xml", "/b.bin", "/d.xml", "/x.rels", "/x.RELS",
	"/y.äbc", "/e.png", "/f.xml", "/g.png", "/z"}

// ctPackage opens an in-memory package whose content types stream is
// ctFixture.
func ctPackage(t *testing.T) (*Package, *ContentTypes) {
	t.Helper()
	b, err := BuildZip(ZipMember{Name: "[Content_Types].xml", Body: ctFixture},
		ZipMember{Name: "A.xml", Body: "<a/>"}, ZipMember{Name: "c.xml", Body: "<c/>"})
	if err != nil {
		t.Fatal(err)
	}
	p, err := OpenBytes(b, DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	ct, err := p.ContentTypes()
	if err != nil {
		t.Fatal(err)
	}
	return p, ct
}

// naiveLookup is Lookup by definition: the first Override (in the
// stream's namespace) whose part name equals name ignoring case, else the
// first Default whose extension equals name's ignoring case.
func naiveLookup(ct *ContentTypes, name string) string {
	if !strings.HasPrefix(name, "/") {
		name = "/" + name
	}
	kids := ct.root.Elements()
	for _, e := range kids {
		pn, _ := e.Attr("PartName")
		if e.Is(ct.ns, "Override") && strings.EqualFold(pn, name) {
			ty, _ := e.Attr("ContentType")
			return ty
		}
	}
	ext := extension(name)
	for _, e := range kids {
		x, _ := e.Attr("Extension")
		if e.Is(ct.ns, "Default") && strings.EqualFold(x, ext) {
			ty, _ := e.Attr("ContentType")
			return ty
		}
	}
	return "-"
}

// lookups returns Lookup's answer for every name of ctNames, "-" for
// none.
func lookups(ct *ContentTypes) string {
	var out []string
	for _, n := range ctNames {
		ty, ok := ct.Lookup(n)
		if !ok {
			ty = "-"
		}
		out = append(out, n+"="+ty)
	}
	return strings.Join(out, " ")
}

// naiveLookups is lookups by naiveLookup.
func naiveLookups(ct *ContentTypes) string {
	var out []string
	for _, n := range ctNames {
		out = append(out, n+"="+naiveLookup(ct, n))
	}
	return strings.Join(out, " ")
}

// element returns the stream's child whose attr is val.
func element(t *testing.T, ct *ContentTypes, attr, val string) *tree.Node {
	t.Helper()
	for _, e := range ct.root.Elements() {
		if v, _ := e.Attr(attr); v == val {
			return e
		}
	}
	t.Fatalf("fixture lacks %s=%s", attr, val)
	return nil
}

// TestContentTypesIndex: Lookup answers from an index while the stream
// is unmodified, and after every kind of change to the stream (each
// applied to a fresh package whose index is already built) it answers
// what a scan of the stream answers: the methods (SetOverride,
// SetDefault, RemoveOverride, RemoveDefault), Package.AddPart and
// DeletePart, and edits made on the stream's tree directly.
func TestContentTypesIndex(t *testing.T) {
	_, ct := ctPackage(t)
	got, want := lookups(ct), naiveLookups(ct)
	if ct.idx == nil {
		t.Fatal("Lookup on an unmodified stream built no index")
	}
	if got != want {
		t.Fatalf("unmodified:\n got %s\nwant %s", got, want)
	}
	const wantPristine = "/A.xml=t/a /a.xml=t/a a.xml=t/a /c.xml=t/c /b.bin=- /d.xml=t/xml /x.rels=t/rels /x.RELS=t/rels " +
		"/y.äbc=t/abc /e.png=- /f.xml=t/xml /g.png=- /z=-"
	if got != wantPristine {
		t.Fatalf("unmodified:\n got %s\nwant %s", got, wantPristine)
	}
	edits := []struct {
		name string
		edit func(p *Package, ct *ContentTypes) error
	}{
		{"SetOverride new", func(_ *Package, ct *ContentTypes) error { return ct.SetOverride("/f.xml", "t/f") }},
		{"SetOverride existing", func(_ *Package, ct *ContentTypes) error { return ct.SetOverride("/a.xml", "t/a2") }},
		{"SetDefault new", func(_ *Package, ct *ContentTypes) error { return ct.SetDefault("PNG", "t/png") }},
		{"SetDefault existing", func(_ *Package, ct *ContentTypes) error { return ct.SetDefault("Xml", "t/xml2") }},
		{"RemoveOverride", func(_ *Package, ct *ContentTypes) error { ct.RemoveOverride("/A.XML"); return nil }},
		{"RemoveDefault", func(_ *Package, ct *ContentTypes) error { ct.RemoveDefault("xml"); return nil }},
		{"AddPart", func(p *Package, _ *ContentTypes) error { _, err := p.AddPart("/g.png", nil, "t/g"); return err }},
		{"DeletePart", func(p *Package, _ *ContentTypes) error { return p.DeletePart("/c.xml") }},
		{"tree: rename a part name", func(_ *Package, ct *ContentTypes) error {
			return element(t, ct, "PartName", "/c.xml").SetAttr("PartName", "/d.xml")
		}},
		{"tree: change an extension", func(_ *Package, ct *ContentTypes) error {
			return element(t, ct, "Extension", "rels").SetAttr("Extension", "png")
		}},
		{"tree: remove an Override", func(_ *Package, ct *ContentTypes) error {
			return element(t, ct, "PartName", "/A.xml").Remove()
		}},
		{"tree: insert an Override", func(_ *Package, ct *ContentTypes) error {
			el, err := tree.NewElement(ct.ns, "", "Override")
			if err != nil {
				return err
			}
			if err := el.SetAttr("PartName", "/E.png"); err != nil {
				return err
			}
			if err := el.SetAttr("ContentType", "t/e"); err != nil {
				return err
			}
			return ct.root.InsertAt(0, el)
		}},
		{"tree: rename an element", func(_ *Package, ct *ContentTypes) error {
			return element(t, ct, "PartName", "/c.xml").Rename("Default")
		}},
	}
	for _, e := range edits {
		t.Run(e.name, func(t *testing.T) {
			p, ct := ctPackage(t)
			if lookups(ct) != wantPristine || ct.idx == nil {
				t.Fatal("index not built on the unmodified stream")
			}
			if err := e.edit(p, ct); err != nil {
				t.Fatal(err)
			}
			got, want := lookups(ct), naiveLookups(ct)
			if got != want {
				t.Fatalf("after %s:\n got %s\nwant %s", e.name, got, want)
			}
			if got == wantPristine {
				t.Fatalf("after %s nothing changed: the edit does not test the index", e.name)
			}
		})
	}
}

// TestContentTypesLookupAllocs: on an unmodified stream a Lookup of a
// lower-case name costs no allocation, however many Overrides the stream
// holds (the index answers); on a modified one it walks the children
// without building a list of them.
func TestContentTypesLookupAllocs(t *testing.T) {
	p, ct := ctPackage(t)
	for _, modified := range []bool{false, true} {
		if modified {
			if _, err := p.AddPart("/h.bin", nil, "t/h"); err != nil {
				t.Fatal(err)
			}
		}
		ct.Lookup("/c.xml") // build the index while unmodified
		if n := testing.AllocsPerRun(100, func() {
			ct.Lookup("/c.xml")
			ct.Lookup("/x.rels")
			ct.Lookup("/h.bin")
		}); n != 0 {
			t.Errorf("modified=%v: Lookup allocates %.0f times a run", modified, n)
		}
	}
}

// TestContentTypesDefaultFold: the index matches Default extensions as
// strings.EqualFold does, on Unicode case pairs and on looked-up bytes
// that are not UTF-8 (which EqualFold reads as U+FFFD; a stream holding
// them does not parse).
func TestContentTypesDefaultFold(t *testing.T) {
	exts := []string{"k", "K", "ß", "ẞ", "ſ", "S", "\xff", "\xfe", "�", "Ä", "ä"}
	for _, stored := range exts {
		if !utf8.ValidString(stored) {
			continue
		}
		body := `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="` + stored + `" ContentType="t/x"/></Types>`
		b, err := BuildZip(ZipMember{Name: "[Content_Types].xml", Body: body})
		if err != nil {
			t.Fatal(err)
		}
		p, err := OpenBytes(b, DefaultLimits())
		if err != nil {
			t.Fatal(err)
		}
		ct, err := p.ContentTypes()
		if err != nil {
			t.Fatal(err)
		}
		for _, q := range exts {
			_, got := ct.Default(q)
			if want := strings.EqualFold(stored, q); got != want {
				t.Errorf("Default %q stored, %q looked up: found %v, EqualFold %v", stored, q, got, want)
			}
		}
		if ct.idx == nil {
			t.Fatalf("%q: no index on an unmodified stream", stored)
		}
	}
}
