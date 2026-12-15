package apply

import (
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// paragraph.delete of the last paragraph of a story (the body, a header,
// a footer): the paragraph's mark cannot join forward. Deleting a
// paragraph the plan itself inserted there writes nothing, in both change
// modes (rulings R2, R9); deleting the input's own last paragraph removes
// the previous paragraph's mark (ruling B37, docs/contract.md,
// paragraph.delete).

// deleteLastNS are the namespace declarations of deleteLastDoc's story
// parts, with w14 ignorable as Word writes it.
const deleteLastNS = ` xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"` +
	` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"` +
	` xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"` +
	` xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14"`

// deleteLastWord are the attributes Word writes on a paragraph besides
// its w14:paraId: a text id and revision session ids, which a plan that
// writes nothing must keep.
const deleteLastWord = ` w14:textId="77777777" w:rsidR="00EE58C2" w:rsidRDefault="00EE58C2"`

// deleteLastDoc writes a document create made, with a footnote, whose
// body, header and footer are replaced by paragraphs as Word writes
// them (stored ids, revision session ids, mark run properties), and
// returns its path:
//
//   - body: 3C000001 "Body one", 3C000002 "Body two" (centred, bold mark);
//   - header: 1A000001 "Head one", 1A000002 empty (a style and a mark
//     run property, like Cool15788's footers);
//   - footer: 1B000001 empty, 1B000002 "Foot two" (right aligned).
func deleteLastDoc(t *testing.T) string {
	t.Helper()
	out, err := create.Build(`<section data-section="1"><header><p>h</p></header><footer><p>f</p></footer>` +
		`<p>Body one<footnote>A note.</footnote></p><p>Body two</p></section>`)
	if err != nil {
		t.Fatal(err)
	}
	entries := zipEntries(t, out)
	para := func(id, ppr, text string) string {
		s := `<w:p w14:paraId="` + id + `"` + deleteLastWord + `>`
		if ppr != "" {
			s += `<w:pPr>` + ppr + `</w:pPr>`
		}
		if text != "" {
			s += `<w:r w:rsidRPr="00EE58C2"><w:t>` + text + `</w:t></w:r>`
		}
		return s + `</w:p>`
	}
	entries["word/header1.xml"] = []byte(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" + `<w:hdr` + deleteLastNS + `>` +
		para("1A000001", "", "Head one") + para("1A000002", `<w:pStyle w:val="Quote"/><w:rPr><w:i/></w:rPr>`, "") + `</w:hdr>`)
	entries["word/footer1.xml"] = []byte(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" + `<w:ftr` + deleteLastNS + `>` +
		para("1B000001", "", "") + para("1B000002", `<w:jc w:val="right"/>`, "Foot two") + `</w:ftr>`)
	doc := string(entries["word/document.xml"])
	ps := regexp.MustCompile(`<w:p [^>]*>`).FindAllStringIndex(doc, -1)
	if len(ps) != 2 {
		t.Fatalf("create wrote %d body paragraphs, want 2", len(ps))
	}
	sect := strings.Index(doc, "<w:sectPr>")
	body := `<w:p w14:paraId="3C000001"` + deleteLastWord + `>` + doc[ps[0][1]:ps[1][0]]
	entries["word/document.xml"] = []byte(doc[:ps[0][0]] + body +
		para("3C000002", `<w:jc w:val="center"/><w:rPr><w:b/></w:rPr>`, "Body two") + doc[sect:])
	names := []string{"[Content_Types].xml"}
	for name := range entries {
		if name != names[0] {
			names = append(names, name)
		}
	}
	slices.Sort(names[1:])
	members := make([]opc.ZipMember, len(names))
	for i, name := range names {
		members[i] = opc.ZipMember{Name: name, Body: string(entries[name])}
	}
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "last.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// commitPlan reviews and commits specs in mode on a copy of src written
// to dst, and returns the committed result (or the refusal as an error).
func commitPlan(t *testing.T, src, dst, mode string, specs ...ops.Spec) (*Result, error) {
	t.Helper()
	if err := laws.CopyFile(src, dst); err != nil {
		t.Fatal(err)
	}
	text := planOf(t, dst, mode, specs...)
	r, err := runText(dst, text, Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome == Rejected {
		return nil, refusal{r.Diagnostic}
	}
	c, err := runText(dst, text, Options{Commit: r.PreviewKey, Now: "2026-01-01T00:00:00Z", View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if c.Outcome == Rejected {
		return nil, refusal{c.Diagnostic}
	}
	return c, nil
}

// TestDeleteLastPlanMade: paragraph.insert after the last paragraph of
// a story, then paragraph.delete of the inserted paragraph, writes
// nothing in either change mode (R2: parts [] and the file's bytes
// unchanged), and direct mode reads as track then accept (R9). The
// anchors carry Word's attributes and mark run properties, which the
// plan must not rewrite; the header's anchor is empty (Cool15788).
func TestDeleteLastPlanMade(t *testing.T) {
	src := deleteLastDoc(t)
	before := mustRead(t, src)
	for _, c := range []struct{ story, anchor, html string }{
		{"body", "3C000002", "<p>x</p>"},
		{"header", "1A000002", "<p>x</p>"},
		{"header, an empty copy of the empty anchor", "1A000002", `<p data-style="Quote"></p>`},
		{"footer", "1B000002", "<p>x</p>"},
		{"footer, two paragraphs", "1B000002", "<p>x</p>"},
	} {
		specs := []ops.Spec{
			&ops.InsertParagraph{At: ops.InsertAnchor(c.anchor), Position: "after", HTML: ops.ParagraphContent{Items: []string{c.html}}, Alias: new("n")},
		}
		del := []ops.ParagraphAddress{"$n"}
		if strings.HasSuffix(c.story, "two paragraphs") {
			specs = append(specs, &ops.InsertParagraph{At: ops.InsertAnchor("$n"), Position: "after", HTML: ops.ParagraphContent{Items: []string{"<p>y</p>"}}, Alias: new("m")})
			del = append(del, "$m")
		}
		specs = append(specs, &ops.DeleteParagraphs{At: del})
		for _, mode := range []string{laws.Direct, laws.Track} {
			r, err := commitPlan(t, src, filepath.Join(t.TempDir(), "out.docx"), mode, specs...)
			if err != nil {
				t.Errorf("%s, %s: %v", c.story, mode, err)
				continue
			}
			if len(r.Parts) != 0 {
				t.Errorf("%s, %s: insert then delete of the last paragraph wrote %v", c.story, mode, r.Parts)
			}
		}
		dir := t.TempDir()
		out := filepath.Join(dir, "direct.docx")
		if err := applySpecs(t, src, out, laws.Direct, specs...); err != nil {
			t.Fatalf("%s: %v", c.story, err)
		}
		if got := mustRead(t, out); string(got) != string(before) {
			t.Errorf("%s: the direct output's bytes differ from the input's", c.story)
		}
		if _, _, err := directTrackAccept(t, c.story, src, specs...); err != nil {
			t.Errorf("%s: refused: %v", c.story, err)
		}
	}
}

// TestDeleteLastInputParagraph: paragraph.delete of a story's own last
// paragraph (not one the plan made) removes the previous paragraph's
// mark (ruling B37, docs/contract.md, paragraph.delete): what is left is
// one paragraph with the previous paragraph's content and properties,
// its mark's run properties included, in both change modes (track then
// accept all), and direct mode reads as track then accept. Its id is the
// previous paragraph's when that paragraph has content (the body and the
// header rows); after an empty previous paragraph it is the deleted
// paragraph's, and the previous paragraph's id is gone (the footer row).
// The rule is the same in every story.
func TestDeleteLastInputParagraph(t *testing.T) {
	src := deleteLastDoc(t)
	for _, c := range []struct {
		story, last, gone string
		// want matches the story's markup as read shows it after the
		// delete.
		want *regexp.Regexp
	}{
		{"body", "3C000002", "3C000002", regexp.MustCompile(`\n<p id="3C000001">Body one<sup [^\n]*</p>\n</section>`)},
		{"header", "1A000002", "1A000002", regexp.MustCompile(`<header>\n<p id="1A000001">Head one</p>\n</header>`)},
		{"footer, the previous paragraph empty", "1B000002", "1B000001", regexp.MustCompile(`<footer>\n<p id="1B000002"></p>\n</footer>`)},
	} {
		del := &ops.DeleteParagraphs{At: []ops.ParagraphAddress{ops.ParagraphAddress(c.last)}}
		direct, settledOut, err := directTrackAccept(t, c.story, src, del)
		if err != nil {
			t.Errorf("%s: %v", c.story, err)
			continue
		}
		for name, path := range map[string]string{"direct": direct, "track then accept": settledOut} {
			m := readMarkup(t, path)
			if !c.want.MatchString(m) {
				t.Errorf("%s, %s: markup does not match %s:\n%s", c.story, name, c.want, m)
			}
			if strings.Contains(m, `"`+c.gone+`"`) {
				t.Errorf("%s, %s: the joined paragraph's id %s is still there", c.story, name, c.gone)
			}
			// The header's deleted last paragraph had a style and an
			// italic mark; the previous paragraph had neither.
			if hdr := string(zipEntries(t, mustRead(t, path))["word/header1.xml"]); c.story == "header" && (strings.Contains(hdr, "Quote") || strings.Contains(hdr, "<w:i/>")) {
				t.Errorf("%s, %s: the survivor kept the deleted paragraph's properties:\n%s", c.story, name, hdr)
			}
		}
	}
}

// TestDeleteLastNoteParagraph: a footnote's paragraphs, its last one
// included, are outside paragraph.delete (docs/contract.md, section 6):
// refused with operation_failed at the address, in both change modes.
func TestDeleteLastNoteParagraph(t *testing.T) {
	src := deleteLastDoc(t)
	m := readMarkup(t, src)
	i := strings.Index(m, `data-note-body="footnote"`)
	if i < 0 {
		t.Fatalf("no footnote in the markup:\n%s", m)
	}
	id := regexp.MustCompile(`<p id="([0-9A-F]{8})"`).FindStringSubmatch(m[i:])
	if id == nil {
		t.Fatalf("the footnote's paragraph has no id:\n%s", m[i:])
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		_, err := commitPlan(t, src, filepath.Join(t.TempDir(), "out.docx"), mode, &ops.DeleteParagraphs{At: []ops.ParagraphAddress{ops.ParagraphAddress(id[1])}})
		var r refusal
		if !errors.As(err, &r) || r.d.Code != "operation_failed" || r.d.Path != "ops[0].at[0]" {
			t.Errorf("%s: deleting the footnote's last paragraph gave %v, want operation_failed at ops[0].at[0]", mode, err)
		}
	}
}
