package apply

import (
	"errors"
	"fmt"
	"maps"
	"math/rand/v2"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/coreprops"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// propsOp is document.set_properties setting one property, as JSON.
func propsOp(t testing.TB, key, v string) sectionOp {
	t.Helper()
	b, err := cli.Marshal(map[string]string{"op": "document.set_properties", key: v})
	if err != nil {
		t.Fatal(err)
	}
	return sectionOp(b)
}

// readProps returns the core properties of the document at path as
// docx read --kind document shows them (its properties object) and
// the part that holds them ("" for none).
func readProps(path string) (map[string]string, string, error) {
	pkg, err := opc.Open(path)
	if err != nil {
		return nil, "", err
	}
	defer pkg.Close() //nolint:errcheck // read only
	name, err := coreprops.Locate(pkg)
	if err != nil {
		return nil, "", err
	}
	data, err := os.ReadFile(path) //nolint:gosec // G304: a law input
	if err != nil {
		return nil, "", err
	}
	r, err := read.Read(data, "document", "", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		return nil, "", err
	}
	obj, ok := r.Value["properties"].(read.Object)
	if !ok {
		return nil, "", fmt.Errorf("read shows properties as %T", r.Value["properties"])
	}
	out := make(map[string]string, len(obj))
	for k, v := range obj {
		str, ok := v.(string)
		if !ok {
			return nil, "", fmt.Errorf("read shows properties.%s as %T", k, v)
		}
		out[k] = str
	}
	return out, name, nil
}

// propsSuite is document.set_properties's five laws: one target per
// writable property the core properties part holds (a document without
// the part has none: adding it is not an untargeted-law change).
func propsSuite(t testing.TB) *laws.Suite[string] {
	s := marginLaw.suite(laws.Direct)
	return &laws.Suite[string]{
		Name: "document.set_properties",
		Read: func(path string) ([]laws.Value[string], error) {
			p, part, err := readProps(path)
			if err != nil || part == "" {
				return nil, err
			}
			var out []laws.Value[string]
			for _, f := range coreprops.Fields {
				if v, ok := p[f.Key]; ok && f.Writable {
					out = append(out, laws.Value[string]{Target: laws.Target{Part: part, Addr: f.Key}, V: v})
				}
			}
			return out, nil
		},
		Show: strconv.Quote,
		Set:  func(tg laws.Target, v string) laws.Op { return propsOp(t, tg.Addr, v) },
		Vary: func(rng *rand.Rand, _ laws.Target, v string) string {
			return v + " <&> " + strconv.Itoa(rng.IntN(1000))
		},
		Apply:   s.Apply,
		Refused: s.Refused,
		Units:   docxedit.Units(),
		Owns:    func(laws.Target, *tree.Node) bool { return true },
		Fail:    func() laws.Op { return sectionOp(`{"op":"section.set_margins","at":"section:999","top":1}`) },
	}
}

// propsInputs are the law inputs and write fixtures that have core
// properties, and mixed.docx given every writable property by a plan
// (which adds the part: the creation path).
func propsInputs(t *testing.T) []string {
	t.Helper()
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	made := filepath.Join(t.TempDir(), "mixed-props.docx")
	ops := `[{"op":"document.set_properties","title":"T","subject":"S","creator":"C","keywords":"K","description":"D","category":"G","content_status":"Draft"}]`
	if err := runPlan(filepath.Join(root, "tools", "conformance", "docx", "sources", "mixed.docx"), made, laws.Direct, ops); err != nil {
		t.Fatal(err)
	}
	ins := []string{made}
	for _, in := range sectionLawInputs(t) {
		if _, part, err := readProps(in); err == nil && part != "" {
			ins = append(ins, in)
		}
	}
	return ins
}

// TestSetPropertiesLaws runs document.set_properties's five laws and its
// change-mode law (Same: Word records no revision for a property, so
// both modes write the same) on every input with core properties.
func TestSetPropertiesLaws(t *testing.T) {
	ins := propsInputs(t)
	rep := reportInputs(t, ins, func(t *testing.T, in string, _ int, rep *laws.Report) {
		propsSuite(t).Check(t, storedSectionIDs(t, in), 5, rep)
		s := sectionModeSuite("document.set_properties", `[{"op":"document.set_properties","title":"Mode law","creator":""}]`)
		s.Class = laws.Same
		s.Check(t, in)
	})
	if rep.InverseOK == 0 {
		t.Errorf("no property read back: %v", rep)
	}
	t.Log(rep)
}

// TestSetPropertiesNewPart: a document without core properties gets the
// part (Office's root and namespaces, the elements written), its
// Override and its package relationship; read shows the values; a
// second identical plan writes nothing.
func TestSetPropertiesNewPart(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	dst := filepath.Join(t.TempDir(), "new.docx")
	ops := `[{"op":"document.set_properties","title":"A & B","keywords":""}]`
	if err := runPlan(filepath.Join(root, "tools", "conformance", "docx", "sources", "mixed.docx"), dst, laws.Direct, ops); err != nil {
		t.Fatal(err)
	}
	got := partOf(t, dst, "docProps/core.xml")
	want := `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\r\n" +
		`<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:dcmitype="http://purl.org/dc/dcmitype/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">` +
		`<dc:title>A &amp; B</dc:title><cp:keywords></cp:keywords></cp:coreProperties>`
	if got != want {
		t.Errorf("core.xml:\n%s\nwant\n%s", got, want)
	}
	pkg, err := opc.Open(dst)
	if err != nil {
		t.Fatal(err)
	}
	pt, err := pkg.Part("/docProps/core.xml")
	if err != nil {
		t.Fatal(err)
	}
	if ct, err := pt.ContentType(); err != nil || ct != ctypes.CTPackageCoreProperties {
		t.Errorf("content type %q %v", ct, err)
	}
	pkg.Close() //nolint:errcheck,gosec // read only
	p, part, err := readProps(dst)
	if err != nil || part != "/docProps/core.xml" {
		t.Fatalf("located %q (%v)", part, err)
	}
	if p["title"] != "A & B" || len(p) != 2 {
		t.Errorf("read back %v", p)
	}
	before := mustRead(t, dst)
	if err := runPlanIn(dst, laws.Direct, ops); err != nil {
		t.Fatal(err)
	}
	if string(mustRead(t, dst)) != string(before) {
		t.Error("the same plan again rewrote the document")
	}
}

// withPart returns a copy of the docx at src (in dir) with member name
// holding body.
func withPart(t *testing.T, src, dir, name, body string) string {
	t.Helper()
	entries := zipEntries(t, mustRead(t, src))
	members := []opc.ZipMember{{Name: "[Content_Types].xml", Body: string(entries["[Content_Types].xml"])}}
	for _, n := range slices.Sorted(maps.Keys(entries)) {
		if n == "[Content_Types].xml" || n == name {
			continue
		}
		members = append(members, opc.ZipMember{Name: n, Body: string(entries[n])})
	}
	members = append(members, opc.ZipMember{Name: name, Body: body})
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	out := filepath.Join(dir, "damaged.docx")
	if err := os.WriteFile(out, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return out
}

// TestSetPropertiesDefects (docs/contract.md, section 10): a core
// properties part that cannot be read is left out of read with a note,
// never blocks an edit elsewhere or its save, and document.set_properties
// on it refuses with unreadable_target at the operation.
func TestSetPropertiesDefects(t *testing.T) {
	ins := propsInputs(t)
	for _, c := range []struct{ name, body, note string }{
		{"malformed", `<?xml version="1.0"?><cp:coreProperties xmlns:cp="` + coreprops.NSCore + `"><dc:title>`, "cannot be read"},
		{"wrong root", `<Properties xmlns="x"/>`, "has no cp:coreProperties root"},
	} {
		dir := t.TempDir()
		src := withPart(t, ins[0], dir, "docProps/core.xml", c.body)
		r, err := read.Read(mustRead(t, src), "document", "", read.Options{Equation: math.OMMLToLaTeX})
		if err != nil {
			t.Fatalf("%s: read: %v", c.name, err)
		}
		if p, ok := r.Value["properties"].(read.Object); !ok || len(p) != 0 {
			t.Errorf("%s: properties %v", c.name, r.Value["properties"])
		}
		noted := false
		for _, n := range r.Notes {
			noted = noted || n.At == "docProps/core.xml" && strings.Contains(n.Reason, c.note)
		}
		if !noted {
			t.Errorf("%s: notes %v", c.name, r.Notes)
		}
		if err := runPlan(src, filepath.Join(dir, "other.docx"), laws.Direct, `[{"op":"document.set_even_odd_headers","even_and_odd":true}]`); err != nil {
			t.Errorf("%s: an edit elsewhere: %v", c.name, err)
		} else if got := partOf(t, filepath.Join(dir, "other.docx"), "docProps/core.xml"); got != c.body {
			t.Errorf("%s: the damaged part changed: %q", c.name, got)
		}
		err = runPlan(src, filepath.Join(dir, "set.docx"), laws.Direct, `[{"op":"document.set_properties","title":"x"}]`)
		var r2 refusal
		if !errors.As(err, &r2) || r2.d.Code != "unreadable_target" || r2.d.Path != "ops[0]" {
			t.Errorf("%s: set_properties: %v (%+v)", c.name, err, r2.d)
		}
	}
}

// TestSetPropertiesCorpus runs on every DOCX_CORPUS document Word can
// open as a document: sending read's writable properties back writes
// nothing, and a new title reads back as set through docx read (with
// the part added where the document has none). A document whose core
// properties cannot be read must refuse with unreadable_target.
func TestSetPropertiesCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS not set")
	}
	files := scanCorpus(t, "opens", dir, func(b []byte) bool {
		_, err := model.OpenDocument(b)
		return err == nil
	})
	type counts struct{ identity, set, refused, unreadable int }
	var total counts
	for _, r := range corpustest.Run(t, inputFiles(t, files), func(t *testing.T, f corpustest.File, n *counts) {
		path := laws.Private(t, f.Path)
		p, _, err := readProps(path)
		if err != nil {
			n.unreadable++
			t.Logf("core properties cannot be located: %v", err)
			err := runPlan(path, filepath.Join(t.TempDir(), "x.docx"), laws.Direct, `[{"op":"document.set_properties","title":"x"}]`)
			var r refusal
			if !errors.As(err, &r) || r.d.Code != "unreadable_target" {
				t.Errorf("unreadable core properties (%v): set_properties gave %v", err, err)
			}
			return
		}
		vals := map[string]string{"op": "document.set_properties"}
		for _, f := range coreprops.Fields {
			if v, ok := p[f.Key]; ok && f.Writable {
				vals[f.Key] = v
			}
		}
		if len(vals) > 1 {
			b, err := cli.Marshal(vals)
			if err != nil {
				t.Fatal(err)
			}
			before := mustRead(t, path)
			if err := runPlanIn(path, laws.Direct, "["+string(b)+"]"); err != nil {
				if _, ok := errors.AsType[refusal](err); ok {
					n.refused++
					t.Logf("identity refused: %v", err)
					return
				}
				t.Fatalf("identity: %v", err)
			}
			if string(mustRead(t, path)) != string(before) {
				t.Errorf("identity plan rewrote the document")
			}
			n.identity++
		}
		dst := filepath.Join(t.TempDir(), "titled.docx")
		if err := runPlan(path, dst, laws.Direct, `[{"op":"document.set_properties","title":"Corpus <title> & co"}]`); err != nil {
			if _, ok := errors.AsType[refusal](err); ok {
				n.refused++
				t.Logf("set refused: %v", err)
				return
			}
			t.Fatalf("set: %v", err)
		}
		res, err := read.Read(mustRead(t, dst), "document", "", read.Options{Equation: math.OMMLToLaTeX})
		if err != nil {
			t.Fatalf("read back: %v", err)
		}
		if got, _ := res.Value["properties"].(read.Object)["title"].(string); got != "Corpus <title> & co" {
			t.Errorf("title read back %q", got)
		}
		n.set++
	}) {
		total.identity += r.Value.identity
		total.set += r.Value.set
		total.refused += r.Value.refused
		total.unreadable += r.Value.unreadable
	}
	t.Logf("%d documents: identity %d, title set and read back %d, refused %d, unreadable core properties %d", len(files), total.identity, total.set, total.refused, total.unreadable)
}
