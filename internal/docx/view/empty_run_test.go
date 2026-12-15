package view

import (
	"strings"
	"testing"
)

// TestEmptyRunFormatting (ruling B17): read shows run formatting only for
// runs that hold content (text, a break, a tab or an inline element). A
// run with no content contributes nothing to its paragraph's markup, as
// the paragraph mark's run properties contribute nothing; a run that
// holds a break still carries its formatting onto the paragraph.
func TestEmptyRunFormatting(t *testing.T) {
	const arial = `<w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/></w:rPr>`
	const times = `<w:rPr><w:rFonts w:ascii="Times" w:hAnsi="Times"/><w:b/></w:rPr>`
	for _, c := range []struct{ name, body, want string }{
		{
			"a paragraph whose one run is empty (fdo73550's second paragraph)",
			`<w:p w14:paraId="00000001"><w:pPr><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/></w:rPr></w:pPr><w:r>` + arial + `</w:r></w:p>`,
			`<p id="00000001" data-ord="1"></p>`,
		},
		{
			"a text run and an empty run of another font",
			`<w:p w14:paraId="00000001"><w:r>` + arial + `<w:t>a</w:t></w:r><w:r>` + times + `</w:r></w:p>`,
			`<p id="00000001" data-ord="1" style="font-family:Arial;">a</p>`,
		},
		{
			"an empty run between two text runs",
			`<w:p w14:paraId="00000001"><w:r>` + arial + `<w:t>a</w:t></w:r><w:r>` + times + `</w:r><w:r>` + arial + `<w:t>b</w:t></w:r></w:p>`,
			`<p id="00000001" data-ord="1" style="font-family:Arial;">ab</p>`,
		},
		{
			"a paragraph that is one formatted break",
			`<w:p w14:paraId="00000001"><w:r>` + arial + `<w:br/></w:r><w:r>` + times + `</w:r></w:p>`,
			`<p id="00000001" data-ord="1" style="font-family:Arial;"><br></p>`,
		},
		{
			"a paragraph that is one formatted tab",
			`<w:p w14:paraId="00000001"><w:r>` + times + `</w:r><w:r>` + arial + `<w:tab/></w:r></w:p>`,
			`<p id="00000001" data-ord="1" style="font-family:Arial;"><span data-tab="true">` + "\t" + `</span></p>`,
		},
		{
			"a run that holds only a marker (a rendered page break) holds no content",
			`<w:p w14:paraId="00000001"><w:r>` + times + `<w:lastRenderedPageBreak/></w:r><w:r>` + arial + `<w:t>a</w:t></w:r></w:p>`,
			`<p id="00000001" data-ord="1" style="font-family:Arial;">a</p>`,
		},
		{
			"a field's character runs hold no content (read shows the field by its result)",
			`<w:p w14:paraId="00000001"><w:r>` + times + `<w:fldChar w:fldCharType="begin"/></w:r><w:r>` + arial + `<w:instrText>PAGE</w:instrText></w:r>` +
				`<w:r>` + times + `<w:fldChar w:fldCharType="end"/></w:r><w:r>` + arial + `<w:t>a</w:t></w:r></w:p>`,
			`<p id="00000001" data-ord="1" style="font-family:Arial;"><span data-field="PAGE"`,
		},
		{
			"a field's code run holds no content",
			`<w:p w14:paraId="00000001"><w:r>` + arial + `<w:fldChar w:fldCharType="begin"/></w:r><w:r>` + times + `<w:instrText>PAGE</w:instrText></w:r>` +
				`<w:r>` + arial + `<w:fldChar w:fldCharType="end"/></w:r><w:r>` + arial + `<w:t>a</w:t></w:r></w:p>`,
			`<p id="00000001" data-ord="1" style="font-family:Arial;"><span data-field="PAGE"`,
		},
		{
			"a paragraph that is one formatted break alone",
			`<w:p w14:paraId="00000001"><w:r>` + arial + `<w:br/></w:r></w:p>`,
			`<p id="00000001" data-ord="1" style="font-family:Arial;"><br></p>`,
		},
	} {
		t.Run(c.name, func(t *testing.T) {
			r := render(t, c.body, Markup, Options{})
			if !strings.Contains(r.HTML, c.want) {
				t.Errorf("got %s\nwant %s", r.HTML, c.want)
			}
		})
	}
}
