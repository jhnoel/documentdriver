package coreprops

import (
	"errors"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// officeHead is the head of an Office-authored core.xml (newPart's).
const officeHead = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\r\n" +
	`<cp:coreProperties xmlns:cp="` + NSCore + `" xmlns:dc="` + NSDC + `" xmlns:dcterms="` + NSDCTerms + `" xmlns:dcmitype="` + NSDCMIType + `" xmlns:xsi="` + NSXSI + `">`

// officeCore is an Office-form part with every property read shows.
const officeCore = officeHead + `<dc:title>T &amp; U</dc:title><dc:subject>S</dc:subject><dc:creator>Ada</dc:creator>` +
	`<cp:keywords>k1; k2</cp:keywords><dc:description>D</dc:description><cp:lastModifiedBy>Bob</cp:lastModifiedBy>` +
	`<cp:revision>3</cp:revision><dcterms:created xsi:type="dcterms:W3CDTF">2020-01-02T03:04:05Z</dcterms:created>` +
	`<dcterms:modified xsi:type="dcterms:W3CDTF">2021-01-02T03:04:05Z</dcterms:modified><cp:category>C</cp:category>` +
	`<cp:contentStatus>Draft</cp:contentStatus></cp:coreProperties>`

// pkgWith returns an opened package whose package relationships relate
// core.xml (by relType; none when relType is "", the OPC type twice
// for "two", and for "both" a missing docProps/none.xml by the
// officedocument spelling beside core.xml by the OPC type) holding body.
func pkgWith(t *testing.T, relType, body string) *opc.Package {
	t.Helper()
	pkg, err := opc.OpenBytes(zipWith(t, relType, body), opc.Limits{})
	if err != nil {
		t.Fatal(err)
	}
	return pkg
}

// zipWith returns the zip bytes of the package pkgWith opens.
func zipWith(t *testing.T, relType, body string) []byte {
	t.Helper()
	rels := `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">`
	switch relType {
	case "":
	case "two":
		rels += `<Relationship Id="rId1" Type="` + ctypes.RelMetadataCoreProperties + `" Target="docProps/core.xml"/>` +
			`<Relationship Id="rId2" Type="` + ctypes.RelMetadataCoreProperties + `" Target="docProps/core.xml"/>`
	case "both":
		rels += `<Relationship Id="rId1" Type="` + ctypes.RelHttpSchemasOpenxmlformatsOrgOfficedocument2006RelationshipsMetadataCoreProperties + `" Target="docProps/none.xml"/>` +
			`<Relationship Id="rId2" Type="` + ctypes.RelMetadataCoreProperties + `" Target="docProps/core.xml"/>`
	default:
		rels += `<Relationship Id="rId1" Type="` + relType + `" Target="docProps/core.xml"/>`
	}
	rels += `</Relationships>`
	members := []opc.ZipMember{
		{Name: "[Content_Types].xml", Body: `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/>` +
			`<Override PartName="/docProps/core.xml" ContentType="` + ctypes.CTPackageCoreProperties + `"/></Types>`},
		{Name: "_rels/.rels", Body: rels},
	}
	if body != "" {
		members = append(members, opc.ZipMember{Name: "docProps/core.xml", Body: body})
	}
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	return b
}

// TestParse reads each property of an Office-form part, and the cases a
// property cannot be read on its own.
func TestParse(t *testing.T) {
	p, bad, err := Parse([]byte(officeCore))
	if err != nil || len(bad) != 0 {
		t.Fatalf("Parse: %v %v", err, bad)
	}
	want := [][2]string{{"title", "T & U"}, {"subject", "S"}, {"creator", "Ada"}, {"keywords", "k1; k2"}, {"description", "D"},
		{"last_modified_by", "Bob"}, {"revision", "3"}, {"created", "2020-01-02T03:04:05Z"}, {"modified", "2021-01-02T03:04:05Z"},
		{"category", "C"}, {"content_status", "Draft"}}
	if got := p.Pairs(); !equalPairs(got, want) {
		t.Errorf("Pairs = %v, want %v", got, want)
	}
	for _, c := range []struct {
		name, body string
		want       map[string]string
		bad        string
	}{
		{"empty and absent", officeHead + `<dc:title/><dc:creator>  x </dc:creator></cp:coreProperties>`, map[string]string{"title": "", "creator": "  x "}, ""},
		{"duplicate", officeHead + `<dc:title>a</dc:title><dc:title>b</dc:title><dc:subject>s</dc:subject></cp:coreProperties>`, map[string]string{"subject": "s"}, "more than one dc:title"},
		{"keyword values", officeHead + `<cp:keywords>a<cp:value>b</cp:value></cp:keywords></cp:coreProperties>`, map[string]string{}, "holds elements"},
		{"other prefix", `<p:coreProperties xmlns:p="` + NSCore + `"><title xmlns="` + NSDC + `">t</title></p:coreProperties>`, map[string]string{"title": "t"}, ""},
		{"wrong namespace", officeHead + `<cp:title>t</cp:title></cp:coreProperties>`, map[string]string{}, ""},
	} {
		p, bad, err := Parse([]byte(c.body))
		if err != nil {
			t.Errorf("%s: %v", c.name, err)
			continue
		}
		if got := p.Map(); !equalMaps(got, c.want) {
			t.Errorf("%s: %v, want %v", c.name, got, c.want)
		}
		if c.bad == "" && len(bad) != 0 || c.bad != "" && (len(bad) != 1 || !strings.Contains(bad[0], c.bad)) {
			t.Errorf("%s: left out %v, want %q", c.name, bad, c.bad)
		}
	}
	for _, body := range []string{"", "<cp:coreProperties", `<Properties xmlns="x"/>`} {
		if _, _, err := Parse([]byte(body)); err == nil {
			t.Errorf("Parse(%q) read a part", body)
		}
	}
}

// TestRead locates the part through the package relationship and reads
// around every defect with a note.
func TestRead(t *testing.T) {
	for _, c := range []struct {
		name, rel, body string
		ok              bool
		note            string
	}{
		{"office", ctypes.RelMetadataCoreProperties, officeCore, true, ""},
		{"officeDocument spelling", ctypes.RelCoreProperties, officeCore, true, ""},
		{"none", "", "", false, ""},
		{"two", "two", officeCore, false, "_rels/.rels: " + LeftOut + "the package has 2 relationships to core properties; it may have one"},
		{"OPC type beside another spelling", "both", officeCore, true, ""},
		{"part missing", ctypes.RelMetadataCoreProperties, "", false, "_rels/.rels: " + LeftOut + "the package relationship to the core properties names docProps/core.xml, which is not in the package"},
		{"malformed", ctypes.RelMetadataCoreProperties, officeHead + "\n<dc:title>", false, "docProps/core.xml: " + LeftOut + "docProps/core.xml is not well-formed XML (line 3: element <dc:title> not closed)"},
		{"wrong root", ctypes.RelMetadataCoreProperties, `<x/>`, false, "docProps/core.xml: " + LeftOut + "docProps/core.xml has no cp:coreProperties root (its root is <x>)"},
	} {
		p, ok, notes := Read(pkgWith(t, c.rel, c.body))
		if ok != c.ok {
			t.Errorf("%s: ok = %v", c.name, ok)
		}
		if ok && p.Len() != len(Fields) {
			t.Errorf("%s: %d properties", c.name, p.Len())
		}
		if c.note == "" && len(notes) != 0 || c.note != "" && (len(notes) != 1 || notes[0].At+": "+notes[0].Reason != c.note) {
			t.Errorf("%s: notes %v, want %q", c.name, notes, c.note)
		}
	}
}

// noUnits is a plan.Units with no units: every part is declared whole.
type noUnits struct{}

// HasUnits reports false: no part is divided.
func (noUnits) HasUnits(*tree.Document) bool { return false }

// IsUnit reports false.
func (noUnits) IsUnit(*tree.Node) bool { return false }

// Describe names e.
func (noUnits) Describe(e *tree.Node) string { return e.Name() }

// noAdd is an AddPart for packages that already have the part.
func noAdd(string, []byte, string, string) error { return errors.New("no part may be added here") }

// set runs Set on a workspace over pkg and verifies the write set.
func set(t *testing.T, pkg *opc.Package, v Values) (bool, error) {
	t.Helper()
	w := core.New(pkg, core.Format{Units: noUnits{}})
	changed, err := Set(pkg, w, v, noAdd)
	if err == nil {
		if verr := w.Verify(); verr != nil {
			t.Errorf("Verify: %v", verr)
		}
	}
	return changed, err
}

// partText returns core.xml's current bytes.
func partText(t *testing.T, pkg *opc.Package) string {
	t.Helper()
	pt, err := pkg.Part("/docProps/core.xml")
	if err != nil {
		t.Fatal(err)
	}
	b, err := pt.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// TestSet writes into an existing part: a value changed in place, a new
// element at the end (declaring its namespace when the root does not),
// identity writing nothing, and the refusals.
func TestSet(t *testing.T) {
	pkg := pkgWith(t, ctypes.RelMetadataCoreProperties, officeCore)
	if changed, err := set(t, pkg, Values{"title": "T & U", "creator": "Ada", "content_status": "Draft"}); err != nil || changed {
		t.Fatalf("identity: changed %v, %v", changed, err)
	}
	if names, err := pkg.ChangedParts(); err != nil || len(names) != 0 {
		t.Fatalf("identity changed %v (%v)", names, err)
	}
	if changed, err := set(t, pkg, Values{"title": "New <t>", "subject": ""}); err != nil || !changed {
		t.Fatalf("set: changed %v, %v", changed, err)
	}
	got := partText(t, pkg)
	want := strings.Replace(strings.Replace(officeCore, "T &amp; U", "New &lt;t&gt;", 1), "<dc:subject>S</dc:subject>", "<dc:subject></dc:subject>", 1)
	if got != want {
		t.Errorf("set wrote\n%s\nwant\n%s", got, want)
	}

	bare := `<cp:coreProperties xmlns:cp="` + NSCore + `"><cp:revision>1</cp:revision></cp:coreProperties>`
	pkg = pkgWith(t, ctypes.RelMetadataCoreProperties, bare)
	if _, err := set(t, pkg, Values{"title": "a\tb\r\nc", "category": "x"}); err != nil {
		t.Fatal(err)
	}
	got = partText(t, pkg)
	want = `<cp:coreProperties xmlns:cp="` + NSCore + `"><cp:revision>1</cp:revision><dc:title xmlns:dc="` + NSDC + `">a	b&#13;
c</dc:title><cp:category>x</cp:category></cp:coreProperties>`
	if got != want {
		t.Errorf("bare root:\n%s\nwant\n%s", got, want)
	}
	p, _, err := Parse([]byte(got))
	if v, _ := p.Get("title"); err != nil || v != "a\tb\r\nc" {
		t.Errorf("read back title %q (%v)", v, err)
	}

	for _, c := range []struct {
		name, body string
		v          Values
		code, path string
		detail     string // an unreadable_target's detail
	}{
		{"nothing", officeCore, Values{}, cli.CodeInvalidOperation, "", ""},
		{"not writable", officeCore, Values{"modified": "x"}, cli.CodeInvalidOperation, "modified", ""},
		{"unknown", officeCore, Values{"version": "x"}, cli.CodeInvalidOperation, "version", ""},
		{"control character", officeCore, Values{"title": "a\x01"}, cli.CodeInvalidOperation, "title", ""},
		{"malformed", officeHead + "<dc:title>", Values{"title": "x"}, cli.CodeUnreadableTarget, "", "docProps/core.xml is not well-formed XML (line 2: element <dc:title> not closed)"},
		{"wrong root", "<x/>", Values{"title": "x"}, cli.CodeUnreadableTarget, "", "docProps/core.xml has no cp:coreProperties root (its root is <x>)"},
		{"duplicate", officeHead + `<dc:title>a</dc:title><dc:title>b</dc:title></cp:coreProperties>`, Values{"title": "x"}, cli.CodeUnreadableTarget, "title", "docProps/core.xml holds more than one dc:title"},
		{"keyword values", officeHead + `<cp:keywords><cp:value>b</cp:value></cp:keywords></cp:coreProperties>`, Values{"keywords": "x"}, cli.CodeUnreadableTarget, "keywords", "cp:keywords in docProps/core.xml holds elements, not only text"},
	} {
		pkg := pkgWith(t, ctypes.RelMetadataCoreProperties, c.body)
		_, err := set(t, pkg, c.v)
		var ce *cli.Error
		if !errors.As(err, &ce) || ce.Code != c.code || ce.Path != c.path {
			t.Errorf("%s: %v, want %s at %q", c.name, err, c.code, c.path)
		}
		if c.code == cli.CodeUnreadableTarget && ce != nil {
			want := Refused
			if c.path != "" {
				want = c.path + " cannot be read in the document's properties, so document.set_properties cannot set it"
			}
			if ce.Message != want || ce.Detail != c.detail {
				t.Errorf("%s: message %q detail %q, want %q and %q", c.name, ce.Message, ce.Detail, want, c.detail)
			}
		}
		if names, _ := pkg.ChangedParts(); len(names) != 0 {
			t.Errorf("%s: refused but changed %v", c.name, names)
		}
	}
	// A defect elsewhere in the part never blocks a write to a readable
	// property.
	pkg = pkgWith(t, ctypes.RelMetadataCoreProperties, officeHead+`<dc:title>a</dc:title><dc:title>b</dc:title></cp:coreProperties>`)
	if _, err := set(t, pkg, Values{"creator": "x"}); err != nil {
		t.Errorf("creator beside a duplicate title: %v", err)
	}
}

// equalPairs reports whether a and b hold the same pairs in order.
func equalPairs(a, b [][2]string) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range a {
		if a[i] != b[i] {
			return false
		}
	}
	return true
}

// equalMaps reports whether a and b hold the same entries.
func equalMaps(a, b map[string]string) bool {
	if len(a) != len(b) {
		return false
	}
	for k, v := range a {
		if w, ok := b[k]; !ok || w != v {
			return false
		}
	}
	return true
}

// TestWritableKeys: Of's keys are exactly the Writable fields, so the
// op fields and the read model cannot drift.
func TestWritableKeys(t *testing.T) {
	var want []string
	for _, f := range Fields {
		if f.Writable {
			want = append(want, f.Key)
		}
	}
	s := func(v string) *string { return &v }
	got := Of(s("a"), s("b"), s("c"), s("d"), s("e"), s("f"), s("g"))
	if len(got) != len(want) {
		t.Fatalf("Of sets %v, want keys %v", got, want)
	}
	for _, k := range want {
		if _, ok := got[k]; !ok {
			t.Errorf("Of has no %s", k)
		}
	}
	if _, _, bad := Check(got); bad {
		t.Errorf("Check refuses every writable key: %v", got)
	}
}
