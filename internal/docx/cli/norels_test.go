package docxcli

import (
	"bytes"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// packageRels returns a package relationships part holding rels, each a
// Relationship element's Type and Target.
func packageRels(rels ...[2]string) []byte {
	var b strings.Builder
	b.WriteString(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` +
		`<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">`)
	for i, r := range rels {
		b.WriteString(`<Relationship Id="rId` + string(rune('1'+i)) + `" Type="` + r[0] + `" Target="` + r[1] + `"/>`)
	}
	b.WriteString(`</Relationships>`)
	return []byte(b.String())
}

// movePart renames part from to to in entries, with its relationships
// part, and rewrites the content types override that names it.
func movePart(entries map[string][]byte, from, to string) {
	entries[to] = entries[from]
	delete(entries, from)
	fromRels, toRels := relsOf(from), relsOf(to)
	if b, ok := entries[fromRels]; ok {
		entries[toRels] = b
		delete(entries, fromRels)
	}
	entries["[Content_Types].xml"] = bytes.ReplaceAll(entries["[Content_Types].xml"], []byte("/"+from), []byte("/"+to))
}

// relsOf is the relationships part of a part name without a leading slash.
func relsOf(part string) string {
	dir, file := filepath.Split(part)
	return dir + "_rels/" + file + ".rels"
}

// TestPackageRelationshipsDefects: read, apply, validate and diff agree on
// a document whose package relationships do not name its main part
// (docs/contract.md, section 10; rulings R7, B67). The main part is found
// only by relationship, never by the name word/document.xml (ruling
// C-batch3-2, replacing the fallback this test first asserted): with no
// _rels/.rels, or one with no officeDocument relationship, read, apply
// in both modes, a no-op apply and diff exit 1 with one invalid_document,
// no path, message exactly "the package has no document part", and write
// nothing; validate still lists the defect. A relationship naming a part
// the package lacks is a missing main part: invalid_document from read,
// apply and diff, naming that part. A main part at another name reached
// by the relationship, or named in another ASCII case, reads and applies
// as before.
func TestPackageRelationshipsDefects(t *testing.T) {
	src := helloDocx(t)
	id := firstParagraph(t, src)
	meta := [2]string{ctypes.RelCoreProperties, "docProps/core.xml"}
	for _, tc := range []struct {
		name    string
		edit    func(map[string][]byte)
		main    string // the main part apply edits; "" when refused
		missing string // the missing main part invalid_document names
		message string // invalid_document's whole message; "" to check missing only
		finding string // validate's finding at _rels/.rels; "" for none
	}{
		{name: "no package relationships", message: "the package has no document part",
			edit:    func(e map[string][]byte) { delete(e, "_rels/.rels") },
			finding: "no officeDocument relationship"},
		{name: "no officeDocument relationship", message: "the package has no document part",
			edit:    func(e map[string][]byte) { e["_rels/.rels"] = packageRels(meta) },
			finding: "no officeDocument relationship"},
		{name: "officeDocument names a missing part", missing: "word/missing.xml",
			edit: func(e map[string][]byte) {
				e["_rels/.rels"] = packageRels([2]string{ctypes.RelOfficeDocument, "word/missing.xml"})
			},
			finding: "relationship officeDocument targets a missing part"},
		{name: "missing part and no word/document.xml", missing: "word/missing.xml",
			edit: func(e map[string][]byte) {
				e["_rels/.rels"] = packageRels([2]string{ctypes.RelOfficeDocument, "word/missing.xml"})
				movePart(e, "word/document.xml", "word/other.xml")
			},
			finding: "relationship officeDocument targets a missing part"},
		{name: "target differs from the part name in case", main: "word/document.xml",
			edit: func(e map[string][]byte) {
				e["_rels/.rels"] = packageRels([2]string{ctypes.RelOfficeDocument, "/Word/Document.XML"})
			}},
		{name: "main part at another name", main: "word/main.xml",
			edit: func(e map[string][]byte) {
				e["_rels/.rels"] = packageRels([2]string{ctypes.RelOfficeDocument, "word/main.xml"})
				movePart(e, "word/document.xml", "word/main.xml")
			}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			entries := zipEntries(t, src)
			tc.edit(entries)
			doc := filepath.Join(t.TempDir(), "in.docx")
			writeZip(t, doc, entries)
			input, err := os.ReadFile(doc)
			if err != nil {
				t.Fatal(err)
			}
			refused := func(what string, code int, errs []cli.Error) {
				t.Helper()
				if code != cli.ExitFailed || len(errs) != 1 || errs[0].Code != cli.CodeInvalidDocument ||
					!strings.Contains(errs[0].Message, tc.missing) || tc.message != "" && (errs[0].Message != tc.message || errs[0].Path != "") {
					t.Errorf("%s: exit %d %+v, want invalid_document naming %s (message %q, no path)", what, code, errs, tc.missing, tc.message)
				}
			}

			code, out, errs := runCLI(t, "read", doc)
			if tc.main == "" {
				refused("read", code, errs)
			} else if code != cli.ExitOK || !strings.Contains(out, "Hello") {
				t.Errorf("read: exit %d %+v %s", code, errs, out)
			}

			for _, mode := range []string{"track", "direct"} {
				out := filepath.Join(t.TempDir(), mode+".docx")
				plan := `{"author":"Ed","change_mode":"` + mode + `","ops":[{"op":"text.replace","at":"` + id + `","select":"Hello","with":"Goodbye"}]}`
				code, res, errs := applyPlan(t, doc, plan, "-o", out)
				if tc.main == "" {
					refused("apply "+mode, code, errs)
					if _, err := os.Stat(out); err == nil {
						t.Errorf("apply %s: a refused plan wrote %s", mode, out)
					}
					continue
				}
				if code != cli.ExitOK {
					t.Errorf("apply %s: exit %d %+v", mode, code, errs)
					continue
				}
				if parts, _ := res["parts"].([]any); !slices.Equal(parts, []any{"/" + tc.main}) {
					t.Errorf("apply %s: parts %v, want [/%s]", mode, parts, tc.main)
				}
				got := zipEntries(t, out)
				if !slices.Equal(slices.Sorted(maps.Keys(got)), slices.Sorted(maps.Keys(entries))) {
					t.Errorf("apply %s: output members %v, want the input's %v", mode,
						slices.Sorted(maps.Keys(got)), slices.Sorted(maps.Keys(entries)))
				}
				if !bytes.Equal(got["_rels/.rels"], entries["_rels/.rels"]) {
					t.Errorf("apply %s: _rels/.rels changed: %q, want %q", mode, got["_rels/.rels"], entries["_rels/.rels"])
				}
				if code, read, errs := runCLI(t, "read", out); code != cli.ExitOK || !strings.Contains(read, "Goodbye") {
					t.Errorf("apply %s: read of the output: exit %d %+v %s", mode, code, errs, read)
				}
				d := diffCLI(t, doc, out, "--changed", "ids")
				if changed, _ := d["changed"].([]any); len(changed) != 1 {
					t.Errorf("diff input and %s output: changed %v, want the edited paragraph", mode, changed)
				}
			}

			noop := `{"author":"Ed","change_mode":"direct","ops":[{"op":"text.replace","at":"` + id + `","select":"Hello","with":"Hello"}]}`
			code, _, errs = applyPlan(t, doc, noop)
			if tc.main == "" {
				refused("no-op apply", code, errs)
			} else if code != cli.ExitOK {
				t.Errorf("no-op apply: exit %d %+v", code, errs)
			}
			if after, err := os.ReadFile(doc); err != nil || !bytes.Equal(after, input) {
				t.Errorf("no-op apply changed the file (%v)", err)
			}

			v := validate(t, doc)
			var at []string
			for _, f := range v.Findings {
				if f.Part == "_rels/.rels" && strings.Contains(f.Message, "officeDocument") {
					at = append(at, strings.TrimPrefix(f.Message, "integrity: "))
				}
			}
			if want := []string{tc.finding}; tc.finding == "" && len(at) != 0 || tc.finding != "" && !slices.Equal(at, want) {
				t.Errorf("validate: findings at _rels/.rels %q, want %q", at, tc.finding)
			}

			code, _, errs = runCLI(t, "diff", doc, doc)
			if tc.main == "" {
				refused("diff", code, errs)
			} else if code != cli.ExitOK {
				t.Errorf("diff: exit %d %+v", code, errs)
			}
		})
	}
}

// TestValidateWithoutPackageRelationships: validate lists every fault of
// the main part apply edits, also when the package relationships do not
// name it (word/document.xml, as read and apply take it): a tracked
// insertion without an author is reported beside the missing
// officeDocument relationship.
func TestValidateWithoutPackageRelationships(t *testing.T) {
	doc, xml := trackedDoc(t)
	i := strings.Index(xml, "<w:ins ")
	if i < 0 {
		t.Fatalf("no tracked insertion in %s", xml)
	}
	broken := xml[:i] + strings.Replace(xml[i:], ` w:author="Ed"`, "", 1)
	if broken == xml {
		t.Fatalf("no w:author=\"Ed\" after the w:ins in %s", xml)
	}
	entries := zipEntries(t, doc)
	entries["word/document.xml"] = []byte(broken)
	delete(entries, "_rels/.rels")
	path := filepath.Join(t.TempDir(), "norels.docx")
	writeZip(t, path, entries)
	var got []string
	for _, f := range validate(t, path).Findings {
		got = append(got, f.Part+": "+f.Message)
	}
	want := []string{
		"_rels/.rels: integrity: no officeDocument relationship",
		"word/document.xml: schema: w:ins lacks required attribute w:author",
	}
	if !slices.Equal(slices.Sorted(slices.Values(got)), want) {
		t.Errorf("findings %q, want %q", got, want)
	}
}

// TestRelationshipsPartNeeded: on a package with no _rels/.rels, an
// operation that must add a relationships part (the package's, for a new
// core properties part; a new header's, for its hyperlink) is refused
// and nothing is written: the tool never makes a _rels/.rels the input
// lacked (owner ruling). Such a package names no main part, so the
// refusal is now the open's: invalid_document, no path, "the package has
// no document part" (ruling C-batch3-2, replacing the unreadable_target
// at the operation this test first asserted). With a _rels/.rels that
// holds only the officeDocument relationship, the same operations apply,
// adding their relationships to it.
func TestRelationshipsPartNeeded(t *testing.T) {
	src := helloDocx(t)
	setProps := `{"change_mode":"direct","ops":[{"op":"document.set_properties","title":"T"}]}`
	header := `{"author":"Ed","change_mode":"direct","ops":[{"op":"header.set","at":"section:final","html":"<p>See <a href=\"https://example.com/\">x</a></p>"}]}`
	office := [2]string{ctypes.RelOfficeDocument, "word/document.xml"}
	for _, tc := range []struct {
		name, plan string
		rels       []byte // nil: no _rels/.rels
		refused    bool
		show       string // what read shows of the applied edit
	}{
		{name: "set_properties without _rels/.rels", plan: setProps, refused: true},
		{name: "header.set with a link without _rels/.rels", plan: header, refused: true},
		{name: "set_properties with only the officeDocument relationship", plan: setProps, rels: packageRels(office), show: `"title":"T"`},
		{name: "header.set with a link with only the officeDocument relationship", plan: header, rels: packageRels(office), show: `https://example.com/`},
	} {
		t.Run(tc.name, func(t *testing.T) {
			entries := zipEntries(t, src)
			delete(entries, "_rels/.rels")
			if tc.rels != nil {
				entries["_rels/.rels"] = tc.rels
			}
			doc := filepath.Join(t.TempDir(), "in.docx")
			writeZip(t, doc, entries)
			input, err := os.ReadFile(doc)
			if err != nil {
				t.Fatal(err)
			}
			code, _, errs := applyPlan(t, doc, tc.plan)
			after, err := os.ReadFile(doc)
			if err != nil {
				t.Fatal(err)
			}
			if tc.refused {
				if code != cli.ExitFailed || len(errs) != 1 || errs[0].Code != cli.CodeInvalidDocument ||
					errs[0].Path != "" || errs[0].Message != "the package has no document part" {
					t.Errorf("apply: exit %d %+v, want invalid_document, no path, %q", code, errs, "the package has no document part")
				}
				if !bytes.Equal(after, input) {
					t.Error("a refused plan changed the file")
				}
				return
			}
			if code != cli.ExitOK {
				t.Fatalf("apply: exit %d %+v", code, errs)
			}
			if _, ok := zipEntries(t, doc)["_rels/.rels"]; !ok {
				t.Error("the output lost _rels/.rels")
			}
			if code, out, errs := runCLI(t, "read", doc); code != cli.ExitOK || !strings.Contains(out, tc.show) {
				t.Errorf("read of the output: exit %d %+v, want %s in %s", code, errs, tc.show, out)
			}
		})
	}
}
