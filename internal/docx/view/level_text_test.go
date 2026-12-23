package view

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
)

// TestListLevelText (ruling B18): read shows a list level's number text as
// stored (w:lvlText), %n standing for level n's number, as
// data-level-text on the list element: a lvlOverride's level wins, a
// bullet's stored text is shown as it is (its marker stays "•"), and a
// level with no w:lvlText shows no attribute.
func TestListLevelText(t *testing.T) {
	const levels = `<w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/></w:lvl>` +
		`<w:lvl w:ilvl="1"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1.%2."/></w:lvl>` +
		`<w:lvl w:ilvl="2"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1.%2.%3."/></w:lvl>`
	numbering := `<w:numbering xmlns:w="` + model.NSW + `">` +
		`<w:abstractNum w:abstractNumId="0">` + levels + `</w:abstractNum>` +
		`<w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="o&amp;&quot;"/></w:lvl></w:abstractNum>` +
		`<w:abstractNum w:abstractNumId="2"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl></w:abstractNum>` +
		`<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>` +
		`<w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>` +
		`<w:num w:numId="3"><w:abstractNumId w:val="2"/></w:num>` +
		`<w:num w:numId="4"><w:abstractNumId w:val="0"/><w:lvlOverride w:ilvl="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="(%1)"/></w:lvl></w:lvlOverride></w:num>` +
		`</w:numbering>`
	item := func(num, level string) string {
		return `<w:p><w:pPr><w:numPr><w:ilvl w:val="` + level + `"/><w:numId w:val="` + num + `"/></w:numPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`
	}
	body := item("1", "2") + item("1", "2") + `<w:p/>` + item("2", "0") + `<w:p/>` + item("3", "0") + `<w:p/>` + item("4", "0")
	d := build(t, map[string]string{
		"word/document.xml":            docHead + body + `</w:body></w:document>`,
		"word/numbering.xml":           numbering,
		"word/_rels/document.xml.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>`,
	})
	r, err := Render(d, Markup, Options{})
	if err != nil {
		t.Fatal(err)
	}
	for _, want := range []string{
		`<ol data-list="1" data-level="2" start="1" type="1" data-level-text="%1.%2.%3."><li data-marker="1.1.1.">`,
		`<li data-marker="1.1.2.">`,
		`<ul data-list="2" data-level="0" data-level-text="o&amp;&quot;"><li data-marker="•">`,
		`<ol data-list="3" data-level="0" start="1" type="1"><li data-marker="">`,
		`<ol data-list="4" data-level="0" start="1" type="1" data-level-text="(%1)"><li data-marker="(1)">`,
	} {
		if !strings.Contains(r.HTML, want) {
			t.Errorf("no %s in\n%s", want, r.HTML)
		}
	}
}

// TestMarkerNotBuilt: an item whose label shows a Roman numeral above
// the largest one built is shown without a marker, also when the number
// is another level's; its neighbours keep theirs.
func TestMarkerNotBuilt(t *testing.T) {
	item := func(level string) string {
		return `<w:p><w:pPr><w:numPr><w:ilvl w:val="` + level + `"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`
	}
	d := build(t, map[string]string{
		"word/document.xml": docHead + item("0") + item("0") + item("1") + item("2") + `</w:body></w:document>`,
		"word/numbering.xml": `<w:numbering xmlns:w="` + model.NSW + `"><w:abstractNum w:abstractNumId="0">` +
			`<w:lvl w:ilvl="0"><w:start w:val="32767"/><w:numFmt w:val="upperRoman"/><w:lvlText w:val="%1."/></w:lvl>` +
			`<w:lvl w:ilvl="1"><w:lvlText w:val="%1.%2"/></w:lvl><w:lvl w:ilvl="2"><w:lvlText w:val="%3"/></w:lvl>` +
			`</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>`,
		"word/_rels/document.xml.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>`,
	})
	r, err := Render(d, Markup, Options{})
	if err != nil {
		t.Fatal(err)
	}
	if n := strings.Count(r.HTML, "<li>"); n != 2 {
		t.Errorf("%d items without a marker, want 2\n%s", n, r.HTML)
	}
	for _, want := range []string{`<li data-marker="` + strings.Repeat("M", 32) + `DCCLXVII.">`, `<li data-marker="1">`} {
		if !strings.Contains(r.HTML, want) {
			t.Errorf("no %s in\n%s", want, r.HTML)
		}
	}
}
