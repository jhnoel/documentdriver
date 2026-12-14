package apply

import (
	"archive/zip"
	"encoding/json"
	"errors"
	"io"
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
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/coreprops"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// propsOp is the document.set_properties operation of a plan, as JSON,
// setting each key of v.
func propsOp(v map[string]string) laws.Op {
	op := map[string]any{"op": "document.set_properties"}
	for k, s := range v {
		op[k] = s
	}
	return op
}

// deckProps returns the summary's properties of the deck at path, its
// notes, and the core properties part ("" for none). It fails, with nil
// properties, where pptx read gives no summary (the deck or its slide
// list cannot be read).
func deckProps(path string) (map[string]string, []model.Omission, string, error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, nil, "", err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return nil, nil, "", err
	}
	if _, err := d.List(); err != nil {
		return nil, nil, "", err
	}
	props, om := d.Properties()
	part, err := coreprops.Locate(p)
	return props, om, part, err
}

// propertiesSuite is document.set_properties's laws: one target per
// writable property the summary shows, its part the core properties
// part (the only part a value change writes).
func propertiesSuite() *laws.Suite[string] {
	return &laws.Suite[string]{
		Name: "document.set_properties",
		Read: func(path string) ([]laws.Value[string], error) {
			props, _, part, err := deckProps(path)
			if err != nil || part == "" {
				return nil, err
			}
			var out []laws.Value[string]
			for _, f := range coreprops.Fields {
				if v, ok := props[f.Key]; ok && f.Writable {
					out = append(out, laws.Value[string]{Target: laws.Target{Part: part, Addr: f.Key}, V: v})
				}
			}
			return out, nil
		},
		Show: strconv.Quote,
		Set:  func(t laws.Target, v string) laws.Op { return propsOp(map[string]string{t.Addr: v}) },
		Vary: func(rng *rand.Rand, _ laws.Target, cur string) string {
			return cur + "\tlaw & <" + strconv.Itoa(rng.IntN(10000)) + ">"
		},
		Apply:   lawPlanApply,
		Refused: func(error) bool { return false },
		Units:   edit.Units(),
		Owns:    func(laws.Target, *tree.Node) bool { return true },
		Fail:    func() laws.Op { return map[string]any{"op": "object.move", "at": "slide1/s999999", "dx": 1} },
	}
}

// allProps are values for every writable property.
var allProps = map[string]string{"title": "T", "subject": "S", "creator": "C", "keywords": "K", "description": "D", "category": "G", "content_status": "Draft"}

// runProps applies a plan of ops (as JSON values) to src, writing out
// ("" for a dry run).
func runProps(t *testing.T, src, out string, opsIn ...laws.Op) (*Result, error) {
	t.Helper()
	b, err := json.Marshal(map[string]any{"ops": opsIn})
	if err != nil {
		t.Fatal(err)
	}
	return Run(src, b, Options{Out: out, DryRun: out == ""})
}

// TestLawsSetProperties: a deck without core properties (the minimal
// fixture) gets the part (Office's root and namespaces, its Override and
// package relationship) and every writable property, the summary shows
// them, and the laws hold on the result.
func TestLawsSetProperties(t *testing.T) {
	src := testdeck.Minimal(t)
	if props, om, part, err := deckProps(src); err != nil || len(props) != 0 || len(om) != 0 || part != "" {
		t.Fatalf("fixture has core properties: %v %v %q (%v)", props, om, part, err)
	}
	out := filepath.Join(t.TempDir(), "props.pptx")
	got, err := runProps(t, src, out, propsOp(allProps))
	if err != nil {
		t.Fatal(err)
	}
	if want := []string{"/[Content_Types].xml", "/_rels/.rels", "/docProps/core.xml"}; !slices.Equal(got.Parts, want) {
		t.Errorf("parts %v, want %v", got.Parts, want)
	}
	if len(got.Changed) != 0 || len(got.Deleted) != 0 || len(got.Hazards) != 0 {
		t.Errorf("changed %s, deleted %v, hazards %v", got.Changed, got.Deleted, got.Hazards)
	}
	p, err := opc.Open(out)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	pt, err := p.Part("/docProps/core.xml")
	if err != nil {
		t.Fatal(err)
	}
	if ct, err := pt.ContentType(); err != nil || ct != ctypes.CTPackageCoreProperties {
		t.Errorf("content type %q (%v)", ct, err)
	}
	props, om, part, err := deckProps(out)
	if err != nil || !maps.Equal(props, allProps) || len(om) != 0 || part != "/docProps/core.xml" {
		t.Errorf("read back %v %v %q (%v), want %v", props, om, part, err, allProps)
	}
	var rep laws.Report
	propertiesSuite().Check(t, out, 61, &rep)
	if rep.InverseOK != 7 || rep.IdentityPlans != 1 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
		t.Errorf("laws exercised too little: %s", rep.String())
	}
	t.Log(rep.String())
	// Sequencing with a slide edit in one plan: both apply, each to its
	// own part.
	both := filepath.Join(t.TempDir(), "both.pptx")
	got, err = runProps(t, out, both, propsOp(map[string]string{"title": "Second"}), map[string]any{"op": "object.move", "at": "slide1/s2", "dx": 10})
	if err != nil || !slices.Equal(got.Parts, []string{"/docProps/core.xml", "/ppt/slides/slide1.xml"}) || len(got.Changed) != 1 {
		t.Errorf("with object.move: %v, parts %v, changed %d", err, got, len(got.Changed))
	}
}

// TestSetPropertiesSummary: the deck summary shows properties between
// layouts and notes, keys sorted, {} when the deck has none, and values
// as stored, without HTML escaping.
func TestSetPropertiesSummary(t *testing.T) {
	src := testdeck.Minimal(t)
	summary := func(path string) string {
		p, err := opc.Open(path)
		if err != nil {
			t.Fatal(err)
		}
		defer p.Close()
		d, err := model.OpenDeck(p)
		if err != nil {
			t.Fatal(err)
		}
		lays, om := d.Layouts()
		props, pom := d.Properties()
		b, err := view.SlideList(nil, lays, props, append(om, pom...), "")
		if err != nil {
			t.Fatal(err)
		}
		return string(b)
	}
	if s := summary(src); !strings.Contains(s, "\n \"properties\": {},\n \"notes\": []\n}") {
		t.Errorf("no properties:\n%s", s)
	}
	out := filepath.Join(t.TempDir(), "props.pptx")
	if _, err := runProps(t, src, out, propsOp(map[string]string{"title": "A <b> & c", "creator": "", "category": "x"})); err != nil {
		t.Fatal(err)
	}
	if s := summary(out); !strings.Contains(s, "\n \"properties\": {\"category\":\"x\",\"creator\":\"\",\"title\":\"A <b> & c\"},\n \"notes\": []\n}") {
		t.Errorf("properties:\n%s", s)
	}
}

// TestSetPropertiesPlanFaults: the plan faults found without the deck,
// each at its path and all together: no property, a control character,
// null, and a field that is not writable.
func TestSetPropertiesPlanFaults(t *testing.T) {
	src := testdeck.Minimal(t)
	for _, c := range []struct {
		plan string
		want []string // code and path of each error
	}{
		{`{"ops":[{"op":"document.set_properties"},{"op":"document.set_properties","title":"a\u0001"},{"op":"document.set_properties","content_status":"\u001f"}]}`,
			[]string{"invalid_operation ops[0]", "invalid_operation ops[1].title", "invalid_operation ops[2].content_status"}},
		{`{"ops":[{"op":"document.set_properties","title":null}]}`, []string{"invalid_plan ops[0].title"}},
		{`{"ops":[{"op":"document.set_properties","modified":"2020-01-01T00:00:00Z"}]}`, []string{"invalid_plan ops[0].modified"}},
		{`{"ops":[{"op":"document.set_properties","at":"slide1","title":"x"}]}`, []string{"invalid_plan ops[0].at"}},
	} {
		_, err := Run(src, []byte(c.plan), Options{DryRun: true})
		var es cli.Errors
		var e *cli.Error
		var got []string
		switch {
		case errors.As(err, &es):
			for _, x := range es {
				got = append(got, x.Code+" "+x.Path)
			}
		case errors.As(err, &e):
			got = []string{e.Code + " " + e.Path}
		}
		if !slices.Equal(got, c.want) {
			t.Errorf("%s: %v (%v), want %v", c.plan, got, err, c.want)
		}
	}
}

// rezip writes a copy of the deck at src with the zip members named in
// over replaced (or added), returning its path.
func rezip(t *testing.T, src string, over map[string]string) string {
	t.Helper()
	zr, err := zip.OpenReader(src)
	if err != nil {
		t.Fatal(err)
	}
	defer zr.Close()
	var ms []opc.ZipMember
	for _, f := range zr.File {
		rc, err := f.Open()
		if err != nil {
			t.Fatal(err)
		}
		b, err := io.ReadAll(rc)
		if cerr := rc.Close(); err == nil {
			err = cerr
		}
		if err != nil {
			t.Fatal(err)
		}
		body, ok := over[f.Name]
		if !ok {
			body = string(b)
		}
		delete(over, f.Name)
		ms = append(ms, opc.ZipMember{Name: f.Name, Body: body})
	}
	for _, name := range slices.Sorted(maps.Keys(over)) {
		ms = append(ms, opc.ZipMember{Name: name, Body: over[name]})
	}
	z, err := opc.BuildZip(ms...)
	if err != nil {
		t.Fatal(err)
	}
	out := filepath.Join(t.TempDir(), "bad.pptx")
	if err := os.WriteFile(out, z, 0o600); err != nil {
		t.Fatal(err)
	}
	return out
}

// TestSetPropertiesDefects (contract §10): core properties that cannot
// be read are left out of the summary with a note at the part, never
// block an edit elsewhere, and document.set_properties refuses at the
// operation (unreadable_target) or, for one broken property, at that
// field while another property still applies. A /docProps/core.xml the
// package does not relate is never adopted: operation_failed.
func TestSetPropertiesDefects(t *testing.T) {
	made := filepath.Join(t.TempDir(), "props.pptx")
	if _, err := runProps(t, testdeck.Minimal(t), made, propsOp(allProps)); err != nil {
		t.Fatal(err)
	}
	head := `<cp:coreProperties xmlns:cp="` + coreprops.NSCore + `" xmlns:dc="` + coreprops.NSDC + `">`
	for _, c := range []struct {
		name, body string
		at         string // the note's at
		path       string // the refusal's path
		props      int    // properties the summary still shows
	}{
		{"not well formed", head + `<dc:title>`, "/docProps/core.xml", "ops[0]", 0},
		{"another root", `<x/>`, "/docProps/core.xml", "ops[0]", 0},
		{"a title stored twice", head + `<dc:title>a</dc:title><dc:title>b</dc:title><dc:subject>s</dc:subject></cp:coreProperties>`, "/docProps/core.xml", "ops[0].title", 1},
	} {
		in := rezip(t, made, map[string]string{"docProps/core.xml": c.body})
		props, om, _, err := deckProps(in)
		if err != nil || len(props) != c.props || len(om) != 1 || om[0].Prop != c.at {
			t.Errorf("%s: summary %v notes %v (%v)", c.name, props, om, err)
		}
		if _, err := runProps(t, in, filepath.Join(t.TempDir(), "o.pptx"), map[string]any{"op": "object.move", "at": "slide1/s2", "dx": 10}); err != nil {
			t.Errorf("%s: an edit elsewhere was blocked: %v", c.name, err)
		}
		_, err = runProps(t, in, "", propsOp(map[string]string{"title": "x"}))
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != c.path {
			t.Errorf("%s: set_properties: %v", c.name, err)
		}
		if c.props > 0 {
			if _, err := runProps(t, in, filepath.Join(t.TempDir(), "s.pptx"), propsOp(map[string]string{"subject": "t"})); err != nil {
				t.Errorf("%s: another property refused: %v", c.name, err)
			}
		}
	}
	// Two package relationships to core properties: the note is at the
	// package relationships.
	rels := `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\r\n" + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/><Relationship Id="rId2" Type="` + ctypes.RelMetadataCoreProperties + `" Target="docProps/core.xml"/><Relationship Id="rId3" Type="` + ctypes.RelMetadataCoreProperties + `" Target="docProps/core.xml"/></Relationships>`
	in := rezip(t, made, map[string]string{"_rels/.rels": rels})
	if props, om, _, err := deckProps(in); len(props) != 0 || len(om) != 1 || om[0].Prop != "/_rels/.rels" {
		t.Errorf("two relationships: summary %v notes %v (%v)", props, om, err)
	}
	var e *cli.Error
	if _, err := runProps(t, in, "", propsOp(map[string]string{"title": "x"})); !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != "ops[0]" {
		t.Errorf("two relationships: set_properties: %v", err)
	}
	// An unrelated /docProps/core.xml: read shows none; a set refuses.
	in = testdeck.MinimalWith(t, map[string][]byte{"docProps/core.xml": []byte(head + `<dc:title>x</dc:title></cp:coreProperties>`)})
	if props, om, _, err := deckProps(in); len(props) != 0 || len(om) != 0 || err != nil {
		t.Errorf("unrelated part: summary %v notes %v (%v)", props, om, err)
	}
	if _, err := runProps(t, in, "", propsOp(map[string]string{"title": "x"})); !errors.As(err, &e) || e.Code != cli.CodeOperationFailed || e.Path != "ops[0]" {
		t.Errorf("unrelated part: set_properties: %v", err)
	}
}

// propsCounts is what the corpus suite exercised on one deck.
type propsCounts struct {
	identity, added, setOK, damaged int
	refused                         map[string]int
	notes                           int
	rep                             laws.Report
}

// damagedMember reports the first part of the deck at path whose zip
// member cannot be read (a wrong checksum or broken data in a damaged
// input), or "". Saving copies such a member through as it is; the
// laws, which read every part to compare it, cannot run on the deck.
func damagedMember(path string) (string, error) {
	p, err := opc.Open(path)
	if err != nil {
		return "", err
	}
	defer p.Close()
	for _, n := range p.Names() {
		pt, err := p.Part(n)
		if err != nil {
			return n, nil
		}
		if _, err := pt.Bytes(); err != nil {
			return n, nil
		}
	}
	return "", nil
}

// TestSetPropertiesCorpus (PPTX_CORPUS): on every corpus deck, read's
// writable properties sent back write nothing, and a new title reads
// back as set (the part added where there is none), changing no part
// but the core properties, the content types and the package
// relationships; the laws run with a budget of one plan (not on a deck
// with a zip member that cannot be read, which they cannot compare). A
// deck pptx read gives no summary for is counted, not set. A refusal
// must be one the contract lists for a broken file, and is logged.
func TestSetPropertiesCorpus(t *testing.T) {
	files := corpustest.Files(testdeck.Corpus(t), os.Getenv("PPTX_CORPUS"))
	t.Parallel()
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, c *propsCounts) {
		c.refused = map[string]int{}
		props, om, located, err := deckProps(f.Path)
		if err != nil && props == nil {
			// The deck has no summary (pptx read refuses it).
			c.refused["no summary"]++
			t.Logf("no summary: %v", err)
			return
		}
		c.notes += len(om)
		back := map[string]string{}
		for _, fl := range coreprops.Fields {
			if v, ok := props[fl.Key]; ok && fl.Writable {
				back[fl.Key] = v
			}
		}
		if len(back) > 0 {
			got, err := runProps(t, f.Path, filepath.Join(t.TempDir(), "same.pptx"), propsOp(back))
			switch {
			case err != nil:
				t.Errorf("identity: %v", err)
			case got.Saved != "" || len(got.Parts) != 0:
				t.Errorf("identity wrote %v", got.Parts)
			default:
				c.identity++
			}
		}
		const title = "Corpus <title> & co"
		out := filepath.Join(t.TempDir(), "titled.pptx")
		got, err := runProps(t, f.Path, out, propsOp(map[string]string{"title": title}))
		if err != nil {
			var e *cli.Error
			if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget && e.Code != cli.CodeOperationFailed {
				t.Errorf("set: %v", err)
				return
			}
			c.refused[e.Code+": "+e.Message]++
			t.Logf("set refused: %v", err)
			return
		}
		for _, p := range got.Parts {
			switch opc.PartKey(p) {
			case opc.PartKey(located), opc.PartKey(coreprops.PartName), opc.PartKey(opc.ContentTypesName), opc.PartKey("/_rels/.rels"):
			default:
				t.Errorf("set changed %s", p)
			}
		}
		if located == "" {
			c.added++
		}
		if props, _, _, err := deckProps(out); err != nil || props["title"] != title {
			t.Errorf("title read back %q (%v)", props["title"], err)
			return
		}
		c.setOK++
		if bad, err := damagedMember(f.Path); err != nil || bad != "" {
			c.damaged++
			t.Logf("laws not run: member %s cannot be read (%v)", bad, err)
			return
		}
		s := propertiesSuite()
		s.Budget = 1
		s.Check(t, f.Path, uint64(f.Index), &c.rep)
	})
	var sum propsCounts
	sum.refused = map[string]int{}
	for _, r := range res {
		sum.identity += r.Value.identity
		sum.added += r.Value.added
		sum.setOK += r.Value.setOK
		sum.damaged += r.Value.damaged
		sum.notes += r.Value.notes
		for k, v := range r.Value.refused {
			sum.refused[k] += v
		}
		sum.rep.Add(r.Value.rep)
	}
	t.Logf("%d decks: identity no-op %d, title set and read back %d (part added %d), laws not run on a damaged member %d, notes %d, refused %v; %s",
		len(files), sum.identity, sum.setOK, sum.added, sum.damaged, sum.notes, sum.refused, sum.rep.String())
	if sum.setOK == 0 && !corpustest.Sharded() {
		t.Error("no corpus deck took a title")
	}
}
