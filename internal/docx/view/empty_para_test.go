package view

import (
	"strings"
	"testing"
)

// TestEmptyParagraphNoRunCSS (ruling B24, B17 addendum): a paragraph
// whose markup shows no content carries no run CSS, whatever the source:
// a run whose only text is empty (tdf131203), or runs whose content the
// view hides (deleted text in the final view, inserted text in the
// original). A run's content counts where the view shows it, and a
// paragraph with text shows what its text runs share, as before.
func TestEmptyParagraphNoRunCSS(t *testing.T) {
	const size = `<w:rPr><w:sz w:val="20"/></w:rPr>`
	const arial = `<w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/></w:rPr>`
	del := func(body string) string {
		return `<w:del w:id="1" w:author="a" w:date="2020-01-01T00:00:00Z">` + body + `</w:del>`
	}
	ins := func(body string) string {
		return `<w:ins w:id="2" w:author="a" w:date="2020-01-01T00:00:00Z">` + body + `</w:ins>`
	}
	for _, c := range []struct {
		name, body string
		v          View
		want       string
	}{
		{
			"a run whose text is empty (tdf131203's empty paragraphs)",
			`<w:p w14:paraId="00000001"><w:pPr><w:jc w:val="left"/></w:pPr><w:r>` + size + `<w:t/></w:r></w:p>`,
			Markup, `<p id="00000001" data-ord="1" style="text-align:left;"></p>`,
		},
		{
			"the same paragraph with text shows its size",
			`<w:p w14:paraId="00000001"><w:pPr><w:jc w:val="left"/></w:pPr><w:r>` + size + `<w:t>G7</w:t></w:r></w:p>`,
			Markup, `<p id="00000001" data-ord="1" style="font-size:10pt;text-align:left;">G7</p>`,
		},
		{
			"an empty text run beside a text run of another size counts for nothing",
			`<w:p w14:paraId="00000001"><w:r>` + size + `<w:t></w:t></w:r><w:r>` + arial + `<w:t>a</w:t></w:r></w:p>`,
			Markup, `<p id="00000001" data-ord="1" style="font-family:Arial;">`,
		},
		{
			"deleted text in the final view",
			`<w:p w14:paraId="00000001">` + del(`<w:r>`+arial+`<w:delText>gone</w:delText></w:r>`) + `</w:p>`,
			Final, `<p id="00000001" data-ord="1"></p>`,
		},
		{
			"deleted text in the markup view is content",
			`<w:p w14:paraId="00000001">` + del(`<w:r>`+arial+`<w:delText>gone</w:delText></w:r>`) + `</w:p>`,
			Markup, `<p id="00000001" data-ord="1" style="font-family:Arial;"><del`,
		},
		{
			"inserted text in the original view",
			`<w:p w14:paraId="00000001">` + ins(`<w:r>`+arial+`<w:t>new</w:t></w:r>`) + `</w:p>`,
			Original, `<p id="00000001" data-ord="1"></p>`,
		},
		{
			"in the final view a deleted run does not join the lift",
			`<w:p w14:paraId="00000001">` + del(`<w:r>`+size+`<w:delText>x</w:delText></w:r>`) + `<w:r>` + arial + `<w:t>a</w:t></w:r></w:p>`,
			Final, `<p id="00000001" data-ord="1" style="font-family:Arial;">a</p>`,
		},
		{
			"a field read shows by its placeholder: its character runs format nothing",
			`<w:p w14:paraId="00000001"><w:r>` + arial + `<w:fldChar w:fldCharType="begin"/></w:r><w:r>` + arial + `<w:instrText>PAGE</w:instrText></w:r>` +
				`<w:r>` + arial + `<w:fldChar w:fldCharType="end"/></w:r></w:p>`,
			Markup, `<p id="00000001" data-ord="1"><span data-field="PAGE"`,
		},
		{
			"a document with no styles part shows no size it does not store",
			`<w:p w14:paraId="00000001"><w:r><w:t>a</w:t></w:r></w:p>`,
			Markup, `<p id="00000001" data-ord="1">a</p>`,
		},
	} {
		t.Run(c.name, func(t *testing.T) {
			r := render(t, c.body, c.v, Options{})
			if !strings.Contains(r.HTML, c.want) {
				t.Errorf("got %s\nwant %s", r.HTML, c.want)
			}
		})
	}
}
