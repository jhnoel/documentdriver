package apply

import (
	"errors"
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
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// vsdxProp is document.set_properties setting key to v.
func vsdxProp(key, v string) *ops.DocumentSetPropertiesSpec {
	s := &ops.DocumentSetPropertiesSpec{}
	dst := map[string]**string{"title": &s.Title, "subject": &s.Subject, "creator": &s.Creator, "keywords": &s.Keywords,
		"description": &s.Description, "category": &s.Category, "content_status": &s.ContentStatus}[key]
	*dst = &v
	return s
}

// drawingProps returns the summary's properties of the drawing at path,
// its notes, and the core properties part ("" for none).
func drawingProps(path string) (map[string]string, []read.Note, string, error) {
	data, err := os.ReadFile(path) //nolint:gosec // test input
	if err != nil {
		return nil, nil, "", err
	}
	sum, err := read.Document(data, "BASE")
	if err != nil {
		return nil, nil, "", err
	}
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		return nil, nil, "", err
	}
	defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	part, err := coreprops.Locate(pkg)
	if sum.Properties == nil {
		sum.Properties = map[string]string{}
	}
	return sum.Properties, sum.Notes, part, err
}

// vsdxPropsSuite is document.set_properties's laws on a drawing: one
// target per writable property the summary shows.
func vsdxPropsSuite() *laws.Suite[string] {
	return &laws.Suite[string]{
		Name: "document.set_properties",
		Read: func(path string) ([]laws.Value[string], error) {
			props, _, part, err := drawingProps(path)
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
		Set:  func(t laws.Target, v string) laws.Op { return vsdxProp(t.Addr, v) },
		Vary: func(rng *rand.Rand, _ laws.Target, cur string) string {
			return cur + " <" + strconv.Itoa(rng.IntN(1000)) + "> & law"
		},
		Apply:   lawApply,
		Refused: lawRefused,
		Units:   edit.Units(),
		Owns:    func(laws.Target, *tree.Node) bool { return true },
		Fail:    lawFail,
	}
}

// allVsdxProps sets every writable property.
func allVsdxProps() ops.Spec {
	v := func(s string) *string { return &s }
	return &ops.DocumentSetPropertiesSpec{Title: v("T"), Subject: v("S"), Creator: v("C"), Keywords: v("K"), Description: v("D"),
		Category: v("G"), ContentStatus: v("Draft")}
}

// TestLawsSetProperties: a drawing without core properties (V1) gets
// the part, its Override and its package relationship, with every
// writable property, which the summary shows; the blank drawing's part
// (created and modified only) gains them in place; the laws hold on
// both results. Visio is not available: that Visio opens the outputs
// is not checked here.
func TestLawsSetProperties(t *testing.T) {
	var rep laws.Report
	for i, src := range []string{vsdxtest.Fixture(t, "v1-minimal"), vsdxtest.Blank(t)} {
		out := filepath.Join(t.TempDir(), "props.vsdx")
		got, err := Run(src, &ops.Plan{Ops: []ops.Spec{allVsdxProps()}}, Options{Out: out})
		if err != nil {
			t.Fatal(err)
		}
		props, notes, part, err := drawingProps(out)
		want := map[string]string{"title": "T", "subject": "S", "creator": "C", "keywords": "K", "description": "D", "category": "G", "content_status": "Draft"}
		if i == 1 {
			want["created"], want["modified"] = "2000-01-01T00:00:00Z", "2000-01-01T00:00:00Z"
		}
		if err != nil || !maps.Equal(props, want) || len(notes) != 0 || part != "/docProps/core.xml" {
			t.Errorf("%d: read back %v %v at %q (%v)", i, props, notes, part, err)
		}
		if i == 0 {
			if len(got.Parts) != 3 {
				t.Errorf("parts %v", got.Parts)
			}
			data, err := os.ReadFile(out) //nolint:gosec // test output
			if err != nil {
				t.Fatal(err)
			}
			pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
			if err != nil {
				t.Fatal(err)
			}
			pt, err := pkg.Part(coreprops.PartName)
			if err != nil {
				t.Fatal(err)
			}
			if ct, err := pt.ContentType(); err != nil || ct != ctypes.CTPackageCoreProperties {
				t.Errorf("content type %q (%v)", ct, err)
			}
		}
		vsdxPropsSuite().Check(t, out, uint64(71+i), &rep)
	}
	if rep.InverseOK != 14 || rep.IdentityPlans != 2 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
		t.Errorf("laws exercised too little: %s", rep.String())
	}
	t.Log(rep.String())
}

// TestSetPropertiesDefects (contract §10): core properties that cannot
// be read are left out of the summary with a note, never block an edit
// elsewhere, and document.set_properties refuses with unreadable_target.
func TestSetPropertiesDefects(t *testing.T) {
	blank, err := os.ReadFile(vsdxtest.Blank(t))
	if err != nil {
		t.Fatal(err)
	}
	pkg, err := opc.OpenBytes(blank, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	defer pkg.Close() //nolint:errcheck // in memory
	for _, bad := range []string{`<cp:coreProperties xmlns:cp="` + coreprops.NSCore + `"><dc:title>`, `<x/>`} {
		var members []opc.ZipMember
		names := pkg.Names()
		slices.SortStableFunc(names, func(a, b string) int {
			if a == opc.ContentTypesName {
				return -1
			}
			if b == opc.ContentTypesName {
				return 1
			}
			return 0
		})
		for _, name := range names {
			pt, err := pkg.Part(name)
			if err != nil {
				t.Fatal(err)
			}
			b, err := pt.Original()
			if err != nil {
				t.Fatal(err)
			}
			body := string(b)
			if name == coreprops.PartName {
				body = bad
			}
			members = append(members, opc.ZipMember{Name: strings.TrimPrefix(name, "/"), Body: body})
		}
		z, err := opc.BuildZip(members...)
		if err != nil {
			t.Fatal(err)
		}
		in := filepath.Join(t.TempDir(), "bad.vsdx")
		if err := os.WriteFile(in, z, 0o600); err != nil {
			t.Fatal(err)
		}
		props, notes, _, err := drawingProps(in)
		if err != nil || len(props) != 0 || len(notes) != 1 || notes[0].At != "docProps/core.xml" {
			t.Errorf("%s: summary %v notes %v (%v)", bad, props, notes, err)
		}
		if _, err := Run(in, &ops.Plan{Ops: []ops.Spec{&ops.PageRenameSpec{At: "page0", Name: "Renamed"}}}, Options{DryRun: true}); err != nil {
			t.Errorf("%s: an edit elsewhere was blocked: %v", bad, err)
		}
		_, err = Run(in, &ops.Plan{Ops: []ops.Spec{vsdxProp("title", "x")}}, Options{DryRun: true})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != "ops[0]" {
			t.Errorf("%s: set_properties: %v", bad, err)
		}
	}
}

// TestSetPropertiesCorpus: on every VSDX_CORPUS drawing with a summary,
// read's writable properties sent back write nothing, and a new title
// reads back as set, changing only the core properties (and, when the
// part is added, the content types and package relationships). Visio
// is not available: that Visio opens the outputs is not checked here.
func TestSetPropertiesCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		props, _, located, err := drawingProps(f.Path)
		if err != nil && props != nil {
			// The summary reads (with a note); the part cannot be
			// located, so a write refuses.
			_, err := Run(f.Path, &ops.Plan{Ops: []ops.Spec{vsdxProp("title", "x")}}, Options{DryRun: true})
			var e *cli.Error
			if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget {
				t.Errorf("set on unlocatable core properties: %v", err)
			}
			(*r)["unlocatable, set refused"]++
			return
		}
		if err != nil {
			t.Logf("no summary: %v", err)
			(*r)["no summary"]++
			return
		}
		var back []ops.Spec
		for _, fl := range coreprops.Fields {
			if v, ok := props[fl.Key]; ok && fl.Writable {
				back = append(back, vsdxProp(fl.Key, v))
			}
		}
		if len(back) > 0 {
			got, err := Run(f.Path, &ops.Plan{Ops: back}, Options{Out: filepath.Join(t.TempDir(), "same.vsdx")})
			switch {
			case err != nil:
				t.Errorf("identity: %v", err)
			case got.Saved != "" || len(got.Parts) != 0:
				t.Errorf("identity wrote %v", got.Parts)
			default:
				(*r)["identity"]++
			}
		}
		out := filepath.Join(t.TempDir(), "titled.vsdx")
		got, err := Run(f.Path, &ops.Plan{Ops: []ops.Spec{vsdxProp("title", "Corpus <title> & co")}}, Options{Out: out})
		if err != nil {
			var e *cli.Error
			if !errors.As(err, &e) || (e.Code != cli.CodeUnreadableTarget && e.Code != cli.CodeOperationFailed) {
				t.Errorf("set: %v", err)
				return
			}
			t.Logf("set refused: %v", err)
			(*r)["set "+e.Code]++
			return
		}
		for _, p := range got.Parts {
			switch opc.PartKey(p) {
			case opc.PartKey(located), opc.PartKey(coreprops.PartName), opc.PartKey(opc.ContentTypesName), opc.PartKey("/_rels/.rels"):
			default:
				t.Errorf("set changed %s", p)
			}
		}
		if props, _, _, err := drawingProps(out); err != nil || props["title"] != "Corpus <title> & co" {
			t.Errorf("title read back %q (%v)", props["title"], err)
		}
		(*r)["set and read back"]++
	})
	total := map[string]int{}
	for _, r := range res {
		for k, v := range r.Value {
			total[k] += v
		}
	}
	t.Logf("%d drawings: %v", len(files), total)
}
