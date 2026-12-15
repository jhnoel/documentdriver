package apply

import (
	"errors"
	"maps"
	"math/rand/v2"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/coreprops"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// propsSet is document.set_properties setting key to v.
func propsSet(key, v string) *ops.DocumentSetProperties {
	o := &ops.DocumentSetProperties{}
	p := map[string]**string{"title": &o.Title, "subject": &o.Subject, "creator": &o.Creator, "keywords": &o.Keywords,
		"description": &o.Description, "category": &o.Category, "content_status": &o.ContentStatus}[key]
	*p = ops.Ptr(v)
	return o
}

// workbookProps returns the summary's properties of the workbook at path
// and the part that holds them ("" for none).
func workbookProps(path string) (map[string]string, string, error) {
	data, err := os.ReadFile(path) //nolint:gosec // test input
	if err != nil {
		return nil, "", err
	}
	wb, err := read.Workbook(data, read.Options{})
	if err != nil {
		return nil, "", err
	}
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		return nil, "", err
	}
	defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	part, err := coreprops.Locate(pkg)
	return wb.Properties, part, err
}

// propertiesSuite is document.set_properties's laws: one target per
// writable property the summary shows, its part the core properties
// part (the only part a value change writes).
func propertiesSuite() *laws.Suite[string] {
	return &laws.Suite[string]{
		Name: "document.set_properties",
		Read: func(path string) ([]laws.Value[string], error) {
			props, part, err := workbookProps(path)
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
		Set:  func(t laws.Target, v string) laws.Op { return propsSet(t.Addr, v) },
		Vary: func(rng *rand.Rand, _ laws.Target, cur string) string {
			return cur + "\tlaw & <" + strconv.Itoa(rng.IntN(10000)) + ">"
		},
		Apply:   lawApplyXlsx,
		Refused: func(error) bool { return false },
		Units:   edit.Units{},
		Owns:    func(laws.Target, *tree.Node) bool { return true },
		Fail: func() laws.Op {
			return &ops.CommentSet{At: ops.AtCell("'dd no such sheet'!A1"), Text: "x"}
		},
	}
}

// propsBook writes a one-sheet workbook with no core properties part.
func propsBook(t *testing.T) string {
	t.Helper()
	in, err := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`}}}.Write(t.TempDir(), "in.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return in
}

// allProps sets every writable property.
func allProps() ops.Spec {
	return &ops.DocumentSetProperties{Title: ops.Ptr("T"), Subject: ops.Ptr("S"), Creator: ops.Ptr("C"), Keywords: ops.Ptr("K"),
		Description: ops.Ptr("D"), Category: ops.Ptr("G"), ContentStatus: ops.Ptr("Draft")}
}

// TestLawsSetProperties: a workbook without core properties gets the
// part (Office's root and namespaces, its Override and package
// relationship) and every writable property, read shows them, and the
// laws hold on the result.
func TestLawsSetProperties(t *testing.T) {
	xlsxtest.Skip(t, func() {
		out := filepath.Join(t.TempDir(), "props.xlsx")
		got, err := Run(propsBook(t), ops.NewPlan(allProps()), Options{Out: out})
		if err != nil {
			t.Fatal(err)
		}
		if want := []string{"/[Content_Types].xml", "/_rels/.rels", "/docProps/core.xml"}; !slices.Equal(got.Parts, want) {
			t.Errorf("parts %v, want %v", got.Parts, want)
		}
		data, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
		if err != nil {
			t.Fatal(err)
		}
		pt, err := pkg.Part("/docProps/core.xml")
		if err != nil {
			t.Fatal(err)
		}
		if ct, err := pt.ContentType(); err != nil || ct != ctypes.CTPackageCoreProperties {
			t.Errorf("content type %q (%v)", ct, err)
		}
		props, _, err := workbookProps(out)
		want := map[string]string{"title": "T", "subject": "S", "creator": "C", "keywords": "K", "description": "D", "category": "G", "content_status": "Draft"}
		if err != nil || !maps.Equal(props, want) {
			t.Errorf("read back %v (%v), want %v", props, err, want)
		}
		var rep laws.Report
		propertiesSuite().Check(t, out, 61, &rep)
		if rep.InverseOK != 7 || rep.IdentityPlans != 1 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
			t.Errorf("laws exercised too little: %s", rep.String())
		}
		t.Log(rep.String())
	})
}

// TestSetPropertiesDefects (contract §10): core properties that cannot
// be read are left out of the summary with a note, never block an edit
// elsewhere, and document.set_properties refuses with unreadable_target.
func TestSetPropertiesDefects(t *testing.T) {
	xlsxtest.Skip(t, func() {
		made := filepath.Join(t.TempDir(), "props.xlsx")
		if _, err := Run(propsBook(t), ops.NewPlan(allProps()), Options{Out: made}); err != nil {
			t.Fatal(err)
		}
		data, err := os.ReadFile(made) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		parts, err := xlsxtest.Parts(data)
		if err != nil {
			t.Fatal(err)
		}
		for _, bad := range []string{`<cp:coreProperties xmlns:cp="` + coreprops.NSCore + `"><dc:title>`, `<x/>`} {
			members := []opc.ZipMember{{Name: "[Content_Types].xml", Body: string(parts["[Content_Types].xml"])}}
			for _, name := range slices.Sorted(maps.Keys(parts)) {
				body := string(parts[name])
				if name == "docProps/core.xml" {
					body = bad
				}
				if name != "[Content_Types].xml" {
					members = append(members, opc.ZipMember{Name: name, Body: body})
				}
			}
			z, err := opc.BuildZip(members...)
			if err != nil {
				t.Fatal(err)
			}
			in := filepath.Join(t.TempDir(), "bad.xlsx")
			if err := os.WriteFile(in, z, 0o600); err != nil {
				t.Fatal(err)
			}
			wb, err := read.Workbook(z, read.Options{})
			if err != nil || len(wb.Properties) != 0 || len(wb.Notes) != 1 || wb.Notes[0].At != "docProps/core.xml" {
				t.Errorf("%s: summary %v notes %v (%v)", bad, wb.Properties, wb.Notes, err)
			}
			if _, err := Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("S!B1"), Value: ops.Num(2)}), Options{Out: filepath.Join(t.TempDir(), "o.xlsx")}); err != nil {
				t.Errorf("%s: an edit elsewhere was blocked: %v", bad, err)
			}
			_, err = Run(in, ops.NewPlan(propsSet("title", "x")), Options{DryRun: true})
			var e *cli.Error
			if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != "ops[0]" {
				t.Errorf("%s: set_properties: %v", bad, err)
			}
		}
	})
}

// TestSetPropertiesCorpus: on every corpus workbook with a summary,
// read's writable properties sent back write nothing, and a new title
// reads back as set (the part added where there is none), leaving every
// part but the core properties, the content types and the package
// relationships byte for byte; a refusal must be one the contract lists
// for a broken file. It logs the counts.
func TestSetPropertiesCorpus(t *testing.T) {
	dir := xlsxCorpus(t)
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	files := corpustest.Files(xlsxFiles(dir), dir)
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		props, located, err := workbookProps(f.Path)
		if err != nil && props != nil {
			// The summary reads (with a note); the part cannot be
			// located, so a write refuses.
			_, err := Run(f.Path, ops.NewPlan(propsSet("title", "x")), Options{DryRun: true})
			var e *cli.Error
			if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget {
				t.Errorf("set on unlocatable core properties: %v", err)
			}
			(*r)["unlocatable, set refused"]++
			return
		}
		if err != nil {
			(*r)["no summary"]++
			return
		}
		back := &ops.DocumentSetProperties{}
		for _, fl := range coreprops.Fields {
			if v, ok := props[fl.Key]; ok && fl.Writable {
				back = propsMerge(back, propsSet(fl.Key, v))
			}
		}
		if back.Title != nil || back.Subject != nil || back.Creator != nil || back.Keywords != nil || back.Description != nil || back.Category != nil || back.ContentStatus != nil {
			got, err := Run(f.Path, ops.NewPlan(back), Options{Out: filepath.Join(t.TempDir(), "same.xlsx")})
			switch {
			case err != nil:
				t.Errorf("identity: %v", err)
			case got.Saved != "" || len(got.Parts) != 0:
				t.Errorf("identity wrote %v", got.Parts)
			default:
				(*r)["identity"]++
			}
		}
		out := filepath.Join(t.TempDir(), "titled.xlsx")
		got, err := Run(f.Path, ops.NewPlan(propsSet("title", "Corpus <title> & co")), Options{Out: out})
		if err != nil {
			var e *cli.Error
			if !errors.As(err, &e) || !corpusRefusals[e.Code] {
				t.Errorf("set: %v", err)
				return
			}
			(*r)["set "+e.Code+": "+classify(e)]++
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
		if props, _, err := workbookProps(out); err != nil || props["title"] != "Corpus <title> & co" {
			t.Errorf("title read back %q (%v)", props["title"], err)
		}
		(*r)["set and read back"]++
	})
	if corpustest.Sharded() {
		return
	}
	total := map[string]int{}
	for _, r := range res {
		for k, v := range r.Value {
			total[k] += v
		}
	}
	t.Logf("%d workbooks: %v", len(files), total)
}

// propsMerge returns a with b's set fields.
func propsMerge(a, b *ops.DocumentSetProperties) *ops.DocumentSetProperties {
	for _, f := range [][2]**string{{&a.Title, &b.Title}, {&a.Subject, &b.Subject}, {&a.Creator, &b.Creator}, {&a.Keywords, &b.Keywords},
		{&a.Description, &b.Description}, {&a.Category, &b.Category}, {&a.ContentStatus, &b.ContentStatus}} {
		if *f[1] != nil {
			*f[0] = *f[1]
		}
	}
	return a
}
