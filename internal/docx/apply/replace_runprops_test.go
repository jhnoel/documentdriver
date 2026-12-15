package apply

import (
	"encoding/json"
	"errors"
	"math/rand/v2"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
	"unicode"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// runPropsBody is the body of the run-properties fixture, one paragraph
// per kind of run property read does not show: complex-script font and
// size (A), proofing, hidden-in-web and language with spelling marks
// between runs and a revision id on a run (B), a size the paragraph's
// style gives, with only a complex-script font set directly (C), and a
// table-of-contents entry, a link to a bookmark holding its text, a tab
// and its PAGEREF field (D), and a paragraph that is one formatted line
// break, whose formatting read shows on the paragraph (E).
const runPropsBody = `<w:p w14:paraId="0000001A"><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:cs="Arial"/><w:szCs w:val="28"/></w:rPr><w:t>Something</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000001B"><w:r w:rsidRPr="00A1B2C3"><w:rPr><w:noProof/><w:webHidden/><w:lang w:val="en-GB" w:bidi="ar-SA"/></w:rPr><w:t xml:space="preserve">Plain </w:t></w:r>` +
	`<w:proofErr w:type="spellStart"/><w:r><w:rPr><w:b/><w:bCs/><w:noProof/></w:rPr><w:t>bold</w:t></w:r><w:proofErr w:type="spellEnd"/>` +
	`<w:r><w:rPr><w:noProof/></w:rPr><w:t xml:space="preserve"> tail</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000001C"><w:pPr><w:pStyle w:val="Big"/></w:pPr><w:r><w:rPr><w:rFonts w:cs="Tahoma"/></w:rPr><w:t>Inherited</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000001D"><w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:rPr><w:noProof/></w:rPr><w:t>Intro</w:t></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:tab/></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:fldChar w:fldCharType="begin"/></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:instrText xml:space="preserve"> PAGEREF _Toc1 \h </w:instrText></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:fldChar w:fldCharType="separate"/></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:t>3</w:t></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:fldChar w:fldCharType="end"/></w:r></w:hyperlink></w:p>` +
	`<w:p w14:paraId="0000001E"><w:pPr><w:rPr><w:color w:val="0000FF"/></w:rPr></w:pPr><w:r w:rsidRPr="003260F1"><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:cs="Arial"/><w:color w:val="0000FF"/><w:sz w:val="4"/><w:szCs w:val="32"/></w:rPr><w:br/></w:r></w:p>` +
	`<w:p w14:paraId="0000001F"><w:bookmarkStart w:id="1" w:name="_Toc1"/><w:r><w:t>Heading</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p>`

// runPropsStyles are the fixture's styles: a 11pt default size and a
// paragraph style Big of 16pt.
const runPropsStyles = `<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">` +
	`<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>` +
	`<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>` +
	`<w:style w:type="paragraph" w:styleId="Big"><w:name w:val="Big"/><w:basedOn w:val="Normal"/><w:rPr><w:sz w:val="32"/></w:rPr></w:style>` +
	`</w:styles>`

// noDefaultStyles are styles with no default paragraph style, so read
// names no style and shows the resolved size (12pt, from the document
// defaults) on every paragraph, as LibreOffice's exports do
// (bnc891663.docx).
const noDefaultStyles = `<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">` +
	`<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr></w:rPrDefault></w:docDefaults>` +
	`<w:style w:type="paragraph" w:styleId="Normal"><w:name w:val="Normal"/></w:style></w:styles>`

// inheritedBody is a paragraph whose run sets only its font (with a
// complex-script one): read shows the size it inherits.
const inheritedBody = `<w:p w14:paraId="0000002A"><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:cs="Arial"/></w:rPr><w:t>Something</w:t></w:r></w:p>`

// runPropsDocx writes the run-properties fixture with body as its body
// (runPropsBody and more) and styles as its styles part; rels are more
// relationships of the document part (after rId1, the styles).
func runPropsDocx(t *testing.T, body, styles string, rels ...string) string {
	t.Helper()
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>`
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: decl + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/><Default Extension="xml" ContentType="application/xml"/>` +
			`<Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/>` +
			`<Override PartName="/word/styles.xml" ContentType="` + ctypes.CTWordprocessingmlStyles + `"/></Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="word/document.xml"/></Relationships>`},
		opc.ZipMember{Name: "word/_rels/document.xml.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + ctypes.RelStyles + `" Target="styles.xml"/>` + strings.Join(rels, "") + `</Relationships>`},
		opc.ZipMember{Name: "word/styles.xml", Body: decl + styles},
		opc.ZipMember{Name: "word/document.xml", Body: decl + `<w:document` + nsDecl + `><w:body>` + body + `<w:sectPr/></w:body></w:document>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "runprops.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// replaceSet is one paragraph.replace of a law plan: the paragraph's
// address and its html ("" at fails).
type replaceSet struct{ at, html string }

// letter matches the first letter of text content outside tags.
var letter = regexp.MustCompile(`>[^<A-Za-z]*[A-Za-z]`)

// replaceValueSuite is paragraph.replace's value suite in direct mode: a
// paragraph's markup as read shows it, set by sending it as the html.
func replaceValueSuite() *laws.Suite[string] {
	return &laws.Suite[string]{
		Name: "paragraph.replace",
		Read: func(path string) ([]laws.Value[string], error) {
			b, err := os.ReadFile(path) //nolint:gosec // G304: a law input
			if err != nil {
				return nil, err
			}
			m, err := markupOf(b)
			if err != nil {
				return nil, err
			}
			ids, els := paragraphElements(m)
			var out []laws.Value[string]
			for _, id := range ids {
				out = append(out, laws.Value[string]{Target: laws.Target{Part: "word/document.xml", Addr: id}, V: els[id]})
			}
			return out, nil
		},
		Show: func(v string) string { return v },
		Set:  func(t laws.Target, v string) laws.Op { return replaceSet{t.Addr, v} },
		// Vary changes the first letter of the paragraph's text.
		Vary: func(_ *rand.Rand, _ laws.Target, cur string) string {
			loc := letter.FindStringIndex(cur)
			if loc == nil {
				return strings.Replace(cur, ">", ">Q", 1)
			}
			i := loc[1] - 1
			c := rune(cur[i])
			n := 'Q'
			if unicode.ToUpper(c) == 'Q' {
				n = 'X'
			}
			if unicode.IsLower(c) {
				n = unicode.ToLower(n)
			}
			return cur[:i] + string(n) + cur[i+1:]
		},
		Apply: func(src, dst string, opsIn []laws.Op) error {
			var list []map[string]any
			for _, o := range opsIn {
				s := o.(replaceSet)
				if s.at == "" {
					list = append(list, map[string]any{"op": "paragraph.replace", "at": "0FFFFFF0", "html": "x"})
					continue
				}
				list = append(list, map[string]any{"op": "paragraph.replace", "at": s.at, "html": s.html})
			}
			b, err := json.Marshal(list)
			if err != nil {
				return err
			}
			return runInPlace(src, dst, laws.Direct, string(b))
		},
		Refused: func(err error) bool {
			var r refusal
			return errors.As(err, &r)
		},
		Units: docxedit.Units(),
		Owns: func(t laws.Target, e *tree.Node) bool {
			if !model.IsW(e, "p") {
				return false
			}
			v, ok := model.Attr(e, "paraId")
			return !ok || strings.EqualFold(v, t.Addr)
		},
		Fail: func() laws.Op { return replaceSet{} },
	}
}

// markupOf is read's markup of the document b.
func markupOf(b []byte) (string, error) {
	res, err := read.Read(b, "document", "", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		return "", err
	}
	m, _ := res.Object()["markup"].(string)
	return m, nil
}

// TestReplaceRunPropertiesLaws runs paragraph.replace's value laws
// (direct mode) on the run-properties fixture: read's markup of every
// paragraph sent back in one plan writes nothing (the file's bytes and
// time stay), a changed letter reads back as sent and leaves the other
// paragraphs, and the plan is atomic and sequences.
func TestReplaceRunPropertiesLaws(t *testing.T) {
	var rep laws.Report
	replaceValueSuite().Check(t, runPropsDocx(t, runPropsBody, runPropsStyles), 1, &rep)
	replaceValueSuite().Check(t, runPropsDocx(t, inheritedBody, noDefaultStyles), 2, &rep)
	if rep.IdentityPlans != 2 || rep.InverseOK == 0 {
		t.Errorf("laws exercised too little: %s", rep)
	}
	t.Logf("paragraph.replace: %s", rep)
}

// TestReplaceKeepsRunProperties: an edited paragraph keeps the run
// properties read does not show on the runs it rewrites, and a property
// the paragraph's style gives stays inherited; a property the html
// changes is the only one that changes.
func TestReplaceKeepsRunProperties(t *testing.T) {
	path := runPropsDocx(t, runPropsBody, runPropsStyles)
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	m, err := markupOf(b)
	if err != nil {
		t.Fatal(err)
	}
	_, els := paragraphElements(m)
	edit := map[string]string{
		"0000001A": strings.Replace(els["0000001A"], "Something", "Some <b>thing</b>", 1),
		"0000001B": strings.Replace(els["0000001B"], "Plain ", "Plainer ", 1),
		"0000001C": strings.Replace(els["0000001C"], "Inherited", "Still inherited", 1),
	}
	var specs []ops.Spec
	for _, id := range []string{"0000001A", "0000001B", "0000001C"} {
		if edit[id] == els[id] {
			t.Fatalf("%s: the edit changed nothing in %s", id, els[id])
		}
		specs = append(specs, &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: edit[id]})
	}
	c := commit(t, path, planOf(t, path, "direct", specs...))
	if c.Outcome != Committed {
		t.Fatalf("%s %+v", c.Outcome, c.Diagnostic)
	}
	got := mainXML(t, path)
	para := func(id string) string {
		return regexp.MustCompile(`<w:p w14:paraId="` + id + `".*?</w:p>`).FindString(got)
	}
	for _, want := range []string{
		`<w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:cs="Arial"/><w:szCs w:val="28"/></w:rPr><w:t xml:space="preserve">Some </w:t></w:r>`,
		`<w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:cs="Arial"/><w:b/><w:szCs w:val="28"/></w:rPr><w:t>thing</w:t></w:r>`,
	} {
		if !strings.Contains(para("0000001A"), want) {
			t.Errorf("A: no %s in %s", want, para("0000001A"))
		}
	}
	// The unchanged "Plain" keeps its run's properties; the new "er"
	// keeps language and proofing but not w:webHidden, which hides text
	// and which read does not show (review batch 2, finding 2).
	for _, want := range []string{
		`<w:rPr><w:noProof/><w:webHidden/><w:lang w:val="en-GB" w:bidi="ar-SA"/></w:rPr><w:t>Plain</w:t>`,
		`<w:rPr><w:noProof/><w:lang w:val="en-GB" w:bidi="ar-SA"/></w:rPr><w:t>er</w:t>`,
	} {
		if !strings.Contains(para("0000001B"), want) {
			t.Errorf("B: no %s in %s", want, para("0000001B"))
		}
	}
	if strings.Contains(para("0000001C"), "<w:sz ") || !strings.Contains(para("0000001C"), `<w:rFonts w:cs="Tahoma"/>`) {
		t.Errorf("C: the inherited size became direct, or the complex-script font went: %s", para("0000001C"))
	}
	after, err := markupOf(mustRead(t, path))
	if err != nil {
		t.Fatal(err)
	}
	_, now := paragraphElements(after)
	for id, want := range edit {
		if now[id] != want {
			t.Errorf("%s: read after write %s, want %s", id, now[id], want)
		}
	}
}

// TestReplaceKeepsInheritedSize: where read shows a run's inherited size
// (no default paragraph style), sending it back writes nothing and an
// edit does not make the size direct.
func TestReplaceKeepsInheritedSize(t *testing.T) {
	path := runPropsDocx(t, inheritedBody, noDefaultStyles)
	m, err := markupOf(mustRead(t, path))
	if err != nil {
		t.Fatal(err)
	}
	_, els := paragraphElements(m)
	el := els["0000002A"]
	if !strings.Contains(el, "font-size:12pt") {
		t.Fatalf("read does not show the inherited size: %s", el)
	}
	c := commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: "0000002A", HTML: el}))
	if c.Outcome != Committed || len(c.Parts) != 0 {
		t.Errorf("identity: %s %v", c.Outcome, c.Parts)
	}
	c = commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: "0000002A", HTML: strings.Replace(el, "Something", "Something new", 1)}))
	if c.Outcome != Committed {
		t.Fatalf("%s %+v", c.Outcome, c.Diagnostic)
	}
	if got := mainXML(t, path); strings.Contains(got, "<w:sz ") || strings.Count(got, `w:cs="Arial"`) != 2 {
		t.Errorf("the inherited size became direct, or the complex-script font went: %s", got)
	}
}

// TestReplaceBreakFormat: a paragraph that is one formatted line break
// sent back as read shows it writes nothing, and with its formatting
// changed keeps the break's run formatting the html names, with the
// properties read does not show.
func TestReplaceBreakFormat(t *testing.T) {
	path := runPropsDocx(t, runPropsBody, runPropsStyles)
	m, err := markupOf(mustRead(t, path))
	if err != nil {
		t.Fatal(err)
	}
	_, els := paragraphElements(m)
	el := els["0000001E"]
	if want := `<p id="0000001E" style="color:#0000FF;font-family:Arial;font-size:2pt;"><br></p>`; el != want {
		t.Fatalf("read: %s, want %s", el, want)
	}
	c := commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: "0000001E", HTML: el}))
	if c.Outcome != Committed || len(c.Parts) != 0 {
		t.Errorf("identity: %s %v", c.Outcome, c.Parts)
	}
	red := strings.Replace(el, "#0000FF", "#FF0000", 1)
	c = commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: "0000001E", HTML: red}))
	if c.Outcome != Committed {
		t.Fatalf("%s %+v", c.Outcome, c.Diagnostic)
	}
	if want := `<w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:cs="Arial"/><w:color w:val="FF0000"/><w:sz w:val="4"/><w:szCs w:val="32"/></w:rPr><w:br/>`; !strings.Contains(mainXML(t, path), want) {
		t.Errorf("no %s in %s", want, mainXML(t, path))
	}
	after, err := markupOf(mustRead(t, path))
	if err != nil {
		t.Fatal(err)
	}
	if _, now := paragraphElements(after); now["0000001E"] != red {
		t.Errorf("read after write %s, want %s", now["0000001E"], red)
	}
}
