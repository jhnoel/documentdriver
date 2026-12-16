package docxcli

import (
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// noteDoc makes a document with a footnote through docx create and
// returns its path and the id of its second paragraph ("Second").
func noteDoc(t *testing.T) (string, string) {
	t.Helper()
	dir := t.TempDir()
	html, doc := filepath.Join(dir, "in.html"), filepath.Join(dir, "notes.docx")
	if err := os.WriteFile(html, []byte("<p>Alpha<footnote>first note</footnote> beta.</p><p>Second</p>"), 0o600); err != nil {
		t.Fatal(err)
	}
	if code, _, errs := runCLI(t, "create", html, "-o", doc); code != 0 {
		t.Fatalf("create: exit %d %+v", code, errs)
	}
	_, stdout, _ := runCLI(t, "read", doc)
	m := regexp.MustCompile(`<p id=\\"([0-9A-F]{8})\\">Second`).FindStringSubmatch(stdout)
	if m == nil {
		t.Fatalf("no Second paragraph: %s", stdout)
	}
	return doc, m[1]
}

// planFile writes a plan of ops (JSON text of the ops list) in direct
// mode and returns its path.
func planFile(t *testing.T, opsJSON string) string {
	t.Helper()
	p := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(p, []byte(`{"change_mode":"direct","author":"a","ops":`+opsJSON+`}`), 0o600); err != nil {
		t.Fatal(err)
	}
	return p
}

// TestUnreadablePartsRefuseAtTheOp (contract section 10): with the
// footnotes, styles or document relationships part damaged, read works
// with a note; an edit that does not need the part applies; one that
// does (a footnote, a comment, accepting every revision) is
// unreadable_target at the op naming the part, never internal, and no
// message carries the internal error chain.
func TestUnreadablePartsRefuseAtTheOp(t *testing.T) {
	doc, second := noteDoc(t)
	footnote := `[{"op":"text.insert","at":"` + second + `","position":"after","select":"Second","html":"<footnote>n</footnote>"}]`
	comment := `[{"op":"comment.add","at":"` + second + `","text":"c"}]`
	acceptAll := `[{"op":"revision.accept","all":true}]`
	elsewhere := `[{"op":"paragraph.insert","at":"` + second + `","position":"after","html":"<p>x</p>"}]`
	for _, c := range []struct {
		name, part, body string   // body "": the part is removed
		refused          []string // plans refused unreadable_target
		applies          []string // plans that apply
	}{
		{"footnotes truncated", "word/footnotes.xml", `<w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:footnote`, []string{footnote}, []string{elsewhere, comment}},
		{"footnotes another root", "word/footnotes.xml", `<x/>`, []string{footnote}, []string{elsewhere, comment}},
		{"footnotes missing, still related", "word/footnotes.xml", "", []string{footnote}, []string{elsewhere, comment, acceptAll}},
		{"styles garbage", "word/styles.xml", "\x00garbage<", []string{footnote}, []string{elsewhere}},
		{"document relationships truncated", "word/_rels/document.xml.rels", `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="`, []string{footnote, comment, acceptAll}, nil},
	} {
		in := laws.WithParts(t, doc, map[string]string{c.part: c.body})
		if c.body == "" {
			in = laws.WithoutParts(t, doc, c.part)
		}
		code, stdout, errs := runCLI(t, "read", in)
		if code != 0 || laws.Unexplained(stdout) != "" {
			t.Errorf("%s: read: exit %d %+v %.300s", c.name, code, errs, stdout)
		}
		for _, ops := range c.applies {
			if code, _, errs := runCLI(t, "apply", in, planFile(t, ops), "--dry-run"); code != 0 {
				t.Errorf("%s: %s: exit %d %+v", c.name, ops, code, errs)
			}
		}
		for _, ops := range c.refused {
			code, _, errs := runCLI(t, "apply", in, planFile(t, ops), "--dry-run")
			if code != 1 || len(errs) != 1 || errs[0].Code != cli.CodeUnreadableTarget || !strings.HasPrefix(errs[0].Path, "ops[0]") ||
				laws.Unexplained(errs[0].Message+" "+errs[0].Detail) != "" || !strings.Contains(errs[0].Message+" "+errs[0].Detail, c.part) {
				t.Errorf("%s: %s: exit %d %+v, want unreadable_target at ops[0] naming %s", c.name, ops, code, errs, c.part)
			}
		}
	}
}

// TestUnreadablePackageRelationships (contract section 10, rulings R7
// and C-batch3-3, replacing the read-with-a-note and apply this test
// first asserted): a document whose _rels/.rels is not well formed has
// no relationship that names its main part, so read and a body edit are
// invalid_document, no path, in opc's words ("_rels/.rels is not
// well-formed XML (line ..."), as in the other three tools, and nothing
// is written.
func TestUnreadablePackageRelationships(t *testing.T) {
	doc, second := noteDoc(t)
	in := laws.WithParts(t, doc, map[string]string{"_rels/.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relation`})
	refused := func(what string, code int, errs []cli.Error) {
		t.Helper()
		if code != 1 || len(errs) != 1 || errs[0].Code != cli.CodeInvalidDocument || errs[0].Path != "" ||
			!strings.HasPrefix(errs[0].Message, "_rels/.rels is not well-formed XML (line ") || laws.Unexplained(errs[0].Message+" "+errs[0].Detail) != "" {
			t.Errorf("%s: exit %d %+v, want invalid_document, no path, _rels/.rels is not well-formed XML", what, code, errs)
		}
	}
	code, _, errs := runCLI(t, "read", in)
	refused("read", code, errs)
	out := filepath.Join(t.TempDir(), "out.docx")
	code, _, errs = runCLI(t, "apply", in, planFile(t, `[{"op":"paragraph.insert","at":"`+second+`","position":"after","html":"<p>added</p>"}]`), "-o", out)
	refused("paragraph.insert", code, errs)
	if _, err := os.Stat(out); err == nil {
		t.Errorf("a refused plan wrote %s", out)
	}
}
