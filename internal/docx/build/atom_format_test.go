package build

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/math"
)

// TestAtomFormat: ruling R1 (read after write): a tab or a break takes
// the formatting of the markup it sits in, never that of the text before
// it, so read shows what was sent; inside a link it is the link's
// content, after the link it is not.
func TestAtomFormat(t *testing.T) {
	const tab = `<span data-tab="true">&#9;</span>`
	opt := Options{Link: func(string) (string, error) { return "rId7", nil }}
	rows := []struct {
		name, in, want string
	}{
		{name: "formatted tab after differently formatted text", in: `<b>How</b><i>` + tab + `</i>2`,
			want: `<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>How</w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:tab/></w:r><w:r><w:t>2</w:t></w:r></w:p>`},
		{name: "plain tab after bold text", in: `<b>How</b>` + tab + `2`,
			want: `<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>How</w:t></w:r><w:r><w:tab/><w:t>2</w:t></w:r></w:p>`},
		{name: "tab with the text's formatting shares its run", in: `<b>How` + tab + `</b>2`,
			want: `<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>How</w:t><w:tab/></w:r><w:r><w:t>2</w:t></w:r></w:p>`},
		{name: "break inside italic", in: `a<i><br/></i>b`,
			want: `<w:p><w:r><w:t>a</w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:br/></w:r><w:r><w:t>b</w:t></w:r></w:p>`},
		{name: "plain break after italic text", in: `<i>a</i><br/>b`,
			want: `<w:p><w:r><w:rPr><w:i/></w:rPr><w:t>a</w:t></w:r><w:r><w:br/><w:t>b</w:t></w:r></w:p>`},
		{name: "tab inside the link", in: `<a href="https://e.com"><b>k</b>` + tab + `</a>2`,
			want: `<w:p><w:hyperlink r:id="rId7"><w:r><w:rPr><w:b/></w:rPr><w:t>k</w:t></w:r><w:r><w:tab/></w:r></w:hyperlink><w:r><w:t>2</w:t></w:r></w:p>`},
		{name: "tab after the link", in: `<a href="https://e.com"><b>k</b></a>` + tab + `2`,
			want: `<w:p><w:hyperlink r:id="rId7"><w:r><w:rPr><w:b/></w:rPr><w:t>k</w:t></w:r></w:hyperlink><w:r><w:tab/><w:t>2</w:t></w:r></w:p>`},
	}
	for _, row := range rows {
		h, p, _ := fixture(t)
		items, err := html.ParseFragment("<p>"+row.in+"</p>", math.LaTeXToOMML)
		if err != nil {
			t.Fatalf("%s: %v", row.name, err)
		}
		a, err := ParagraphAtoms(items)
		if err != nil {
			t.Fatalf("%s: %v", row.name, err)
		}
		if _, err := Inline(h, p, nil, a, opt); err != nil {
			t.Fatalf("%s: %v", row.name, err)
		}
		if got := string(p.Bytes()); got != row.want {
			t.Errorf("%s:\ngot  %s\nwant %s", row.name, got, row.want)
		}
	}
}
