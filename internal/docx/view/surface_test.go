package view

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
)

// TestStoriesOnce renders sections that share header and footer parts:
// under Options.StoriesOnce a part is in the markup once and named by the
// other sections, and without it every section shows it.
func TestStoriesOnce(t *testing.T) {
	const rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
	ref := func(kind, id string) string {
		tag := "header"
		if id == "rF" {
			tag = "footer"
		}
		return `<w:` + tag + `Reference w:type="` + kind + `" r:id="` + id + `"/>`
	}
	para := func(text string) string { return `<w:p><w:r><w:t>` + text + `</w:t></w:r></w:p>` }
	part := func(tag, body string) string {
		return `<w:` + tag + ` xmlns:w="` + model.NSW + `">` + body + `</w:` + tag + `>`
	}
	d := build(t, map[string]string{
		"word/document.xml": strings.Replace(docHead, "<w:document", `<w:document xmlns:r="`+rel+`"`, 1) +
			`<w:p><w:pPr><w:sectPr>` + ref("default", "rB") + ref("first", "rA") + `</w:sectPr></w:pPr></w:p>` +
			`<w:p><w:pPr><w:sectPr>` + ref("default", "rB") + ref("even", "rA") + ref("default", "rF") + `</w:sectPr></w:pPr></w:p>` +
			`<w:sectPr>` + ref("default", "rF") + `</w:sectPr></w:body></w:document>`,
		"word/_rels/document.xml.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rA" Type="` + rel + `/header" Target="header1.xml"/>` +
			`<Relationship Id="rB" Type="` + rel + `/header" Target="header2.xml"/>` +
			`<Relationship Id="rF" Type="` + rel + `/footer" Target="footer1.xml"/></Relationships>`,
		"word/header1.xml": part("hdr", para("Head")),
		"word/header2.xml": part("hdr", `<w:p/>`),
		"word/footer1.xml": part("ftr", para("Foot")),
	})
	for _, tc := range []struct {
		once bool
		want []string
	}{
		{false, []string{
			`<header></header>`, `<header data-kind="first">Head</header>`,
			`<header></header>`, `<header data-kind="even">Head</header>`, `<footer>Foot</footer>`,
			`<footer>Foot</footer>`,
		}},
		{true, []string{
			`<header></header>`, `<header data-kind="first">Head</header>`,
			`<header></header>`, `<header data-kind="even" data-same-story="2"></header>`, `<footer>Foot</footer>`,
			`<footer data-same-story="4"></footer>`,
		}},
	} {
		r, err := RenderAgent(d, Markup, Options{StoriesOnce: tc.once})
		if err != nil {
			t.Fatal(err)
		}
		var got []string
		for _, g := range r.Regions {
			if g.Kind == RegionHeader || g.Kind == RegionFooter {
				got = append(got, strings.NewReplacer("\n", "", "<p>", "", "</p>", "").Replace(r.HTML[g.Start:g.End]))
			}
		}
		if g, w := strings.Join(got, "\n"), strings.Join(tc.want, "\n"); g != w {
			t.Errorf("once %v:\n%s\nwant\n%s", tc.once, g, w)
		}
	}
}
