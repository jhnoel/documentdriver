package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestSetPathZeroWidth: a new path on a shape of no width, whose old path
// has one, stores 0 for the coordinates across the shape.
func TestSetPathZeroWidth(t *testing.T) {
	const slide = `<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:cSld><p:spTree>` +
		`<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>` +
		`<p:sp><p:nvSpPr><p:cNvPr id="2" name="line"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="1270000"/></a:xfrm>` +
		`<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="100" h="100">` +
		`<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="0" y="100"/></a:lnTo></a:path></a:pathLst></a:custGeom></p:spPr></p:sp></p:spTree></p:cSld></p:sld>`
	path := testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": []byte(slide)})
	if _, err := Run(path, []byte(`{"ops":[{"op":"object.set","at":"slide1/s2","path":"M0 0 L0 50"}]}`), Options{}); err != nil {
		t.Fatal(err)
	}
	want := `<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="0" y="50"/></a:lnTo>`
	if got := deckParts(t, path)["/ppt/slides/slide1.xml"]; !strings.Contains(got, want) {
		t.Errorf("the slide lacks %s:\n%s", want, got)
	}
}
