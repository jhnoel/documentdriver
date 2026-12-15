package create

import (
	"strings"
	"testing"
)

// TestCreateBreakFormat: a line break that is a run of its own keeps the
// formatting the HTML gives it (a <span style> around it, or the
// paragraph's CSS), read shows it on the paragraph, and that markup
// created again reads the same; a break after text has its own
// formatting too, sharing the text's run only when formatted alike
// (ruling R1).
func TestCreateBreakFormat(t *testing.T) {
	out := created(t, `<p><span style="color:#FF0000;font-size:20pt;"><br></span></p><p>a<span style="color:#00FF00;"><br></span></p>`)
	doc := createdPart(t, out, "/word/document.xml")
	if want := `<w:r><w:rPr><w:color w:val="FF0000"/><w:sz w:val="40"/></w:rPr><w:br/></w:r>`; !strings.Contains(doc, want) {
		t.Errorf("no %s in %s", want, doc)
	}
	if want := `<w:r><w:t>a</w:t></w:r><w:r><w:rPr><w:color w:val="00FF00"/></w:rPr><w:br/></w:r>`; !strings.Contains(doc, want) {
		t.Errorf("no %s in %s", want, doc)
	}
	roundTrip(t, `<p><span style="color:#FF0000;font-size:20pt;"><br></span></p>`, `style="color:#FF0000;font-size:20pt;"><br></p>`)
}
