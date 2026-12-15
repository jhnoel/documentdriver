package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// charStyleOverrideStyles are a default paragraph style and a character
// style Emph (bold, italic, red).
const charStyleOverrideStyles = `<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">` +
	`<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>` +
	`<w:style w:type="character" w:styleId="Emph"><w:name w:val="Emph"/><w:rPr><w:b/><w:i/><w:color w:val="FF0000"/></w:rPr></w:style>` +
	`</w:styles>`

// TestCharacterStyleOverrideRoundTrip sends read's markup of runs whose
// direct properties override their character style back through
// paragraph.replace: in both modes nothing is written, and a write of
// that markup into a plain paragraph gives the run its w:rStyle and the
// direct override.
func TestCharacterStyleOverrideRoundTrip(t *testing.T) {
	body := `<w:p w14:paraId="0000000A"><w:r><w:rPr><w:rStyle w:val="Emph"/><w:i w:val="0"/></w:rPr><w:t>upright</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000B"><w:r><w:rPr><w:i w:val="0"/><w:color w:val="0000FF"/></w:rPr><w:t>plain </w:t></w:r>` +
		`<w:r><w:rPr><w:rStyle w:val="Emph"/><w:i w:val="0"/><w:color w:val="0000FF"/></w:rPr><w:t>blue</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000C"><w:r><w:t>target</w:t></w:r></w:p>`
	path := runPropsDocx(t, body, charStyleOverrideStyles)
	_, els := paragraphElements(readMarkup(t, path))
	wants := map[string]string{
		"0000000A": `<p id="0000000A"><span data-style="Emph" style="font-style:normal;">upright</span></p>`,
		"0000000B": `<span data-style="Emph" style="font-style:normal;color:#0000FF;">blue</span>`,
	}
	for id, want := range wants {
		if !strings.Contains(els[id], want) {
			t.Errorf("%s reads %s, want %s", id, els[id], want)
		}
	}
	for _, mode := range []string{"direct", "track"} {
		for _, id := range []string{"0000000A", "0000000B"} {
			r, err := runText(path, planOf(t, path, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: els[id]}), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome != Previewed || len(r.Parts) != 0 {
				t.Errorf("%s %s: identity replace %s %+v writes %v", mode, id, r.Outcome, r.Diagnostic, r.Parts)
			}
		}
	}
	html := strings.Replace(els["0000000A"], `id="0000000A"`, `id="0000000C"`, 1)
	commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: "0000000C", HTML: html}))
	xml := mainXML(t, path)
	at := strings.Index(xml, `w14:paraId="0000000C"`)
	if at < 0 {
		t.Fatal(xml)
	}
	p := xml[at:]
	p = p[:strings.Index(p, "</w:p>")]
	if !strings.Contains(p, `<w:rStyle w:val="Emph"/>`) || !strings.Contains(p, `<w:i w:val="0"/>`) || !strings.Contains(p, "upright") {
		t.Errorf("written paragraph %s lacks the style or its override", p)
	}
	if got := paragraphElementsOf(t, path)["0000000C"]; got != html {
		t.Errorf("written paragraph reads %s, want %s", got, html)
	}
}

// paragraphElementsOf is read's markup of each addressed paragraph of
// the document at path.
func paragraphElementsOf(t *testing.T, path string) map[string]string {
	t.Helper()
	_, els := paragraphElements(readMarkup(t, path))
	return els
}

// TestEmptyFontNameRoundTrip sends read's markup of runs whose w:rFonts
// names an empty font (font-name-is-empty.docx) back through
// paragraph.replace: read shows their bold and color and no font, and in
// both modes nothing is written.
func TestEmptyFontNameRoundTrip(t *testing.T) {
	styles := `<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">` +
		`<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/></w:rPr></w:style></w:styles>`
	body := `<w:p w14:paraId="0000000A"><w:pPr><w:rPr><w:rFonts w:ascii="" w:cs="" w:hAnsi=""/></w:rPr></w:pPr>` +
		`<w:r><w:rPr><w:rFonts w:ascii="" w:cs="" w:hAnsi=""/><w:b/><w:color w:val="00FF00"/></w:rPr><w:t>End</w:t></w:r>` +
		`<w:r><w:rPr><w:rFonts w:ascii="" w:cs="" w:hAnsi=""/><w:color w:val="00FF00"/></w:rPr><w:t>.</w:t></w:r>` +
		`<w:r><w:rPr><w:rFonts w:ascii="" w:hAnsi="Courier"/></w:rPr><w:t>c</w:t></w:r></w:p>`
	path := runPropsDocx(t, body, styles)
	_, els := paragraphElements(readMarkup(t, path))
	for _, want := range []string{`<span style="color:#00FF00;"><b>End</b></span>`, `<span style="font-family:Courier;">c</span>`} {
		if !strings.Contains(els["0000000A"], want) {
			t.Errorf("reads %s, want %s", els["0000000A"], want)
		}
	}
	for _, mode := range []string{"direct", "track"} {
		r, err := runText(path, planOf(t, path, mode, &ops.ReplaceParagraph{At: "0000000A", HTML: els["0000000A"]}), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome != Previewed || len(r.Parts) != 0 {
			t.Errorf("%s: identity replace %s %+v writes %v: %v", mode, r.Outcome, r.Diagnostic, r.Parts, r.Markup)
		}
	}
}

// TestBadRunValuesRoundTrip sends read's markup of runs with a run
// property value read leaves out (a size of 0, a font CSS cannot hold,
// a hash color, an on/off value that is neither) back through
// paragraph.replace: in both modes nothing is written, so the value
// read could not show stays as it was.
func TestBadRunValuesRoundTrip(t *testing.T) {
	styles := `<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">` +
		`<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:sz w:val="22"/></w:rPr></w:style></w:styles>`
	body := `<w:p w14:paraId="0000000A">` +
		`<w:r><w:rPr><w:sz w:val="0"/><w:b/></w:rPr><w:t>a</w:t></w:r>` +
		`<w:r><w:rPr><w:rFonts w:ascii="Bad!Font" w:hAnsi="Bad!Font"/><w:i/></w:rPr><w:t>b</w:t></w:r>` +
		`<w:r><w:rPr><w:color w:val="#004080"/><w:u/></w:rPr><w:t>c</w:t></w:r>` +
		`<w:r><w:rPr><w:b w:val="maybe"/><w:vertAlign w:val="up"/><w:color w:val="00FF00"/></w:rPr><w:t>d</w:t></w:r></w:p>`
	path := runPropsDocx(t, body, styles)
	_, els := paragraphElements(readMarkup(t, path))
	for _, mode := range []string{"direct", "track"} {
		r, err := runText(path, planOf(t, path, mode, &ops.ReplaceParagraph{At: "0000000A", HTML: els["0000000A"]}), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome != Previewed || len(r.Parts) != 0 {
			t.Errorf("%s: identity replace of %s: %s %+v writes %v: %v", mode, els["0000000A"], r.Outcome, r.Diagnostic, r.Parts, r.Markup)
		}
	}
}
