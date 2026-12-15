package laws

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
)

// eqLawShape is a shape s3 holding an inline equation between runs and
// a display equation in a paragraph of its own, outside
// mc:AlternateContent with a14 declared on the shape, as LibreOffice's
// import-characters.pptx slide1 s5 has it (the equations reduced from
// pandoc's test/pptx-reader/equations.pptx slide1).
const eqLawShape = `<p:sp xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><p:nvSpPr><p:cNvPr id="3" name="TextBox 3"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>` +
	`<p:spPr><a:xfrm><a:off x="457200" y="1371600"/><a:ext cx="2583656" cy="619337"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>` +
	`<p:txBody><a:bodyPr/><a:lstStyle/>` +
	`<a:p><a:r><a:rPr lang="en-US"/><a:t>The mean is </a:t></a:r>` +
	`<a14:m><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath></a14:m>` +
	`<a:r><a:rPr lang="en-US"/><a:t> here.</a:t></a:r></a:p>` +
	`<a:p><a:pPr algn="ctr"/><a14:m><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:r><m:t>E</m:t></m:r><m:r><m:t>=</m:t></m:r><m:r><m:t>m</m:t></m:r></m:oMath></m:oMathPara></a14:m><a:endParaRPr lang="en-US"/></a:p>` +
	`</p:txBody></p:sp>`

// TestTextLawsEquations runs the text laws on a deck whose text holds
// equations: read's html shows each as a placeholder under the shape's
// address (slide1/s3/equation:1, docs/contract.md section 7), which must
// show the same body as text.ReadBody of the p:txBody, and an edit that
// keeps the equations reads back as written.
func TestTextLawsEquations(t *testing.T) {
	path := pptxtest.Deck(t, pptxtest.Slide(pptxtest.Shape(2, "Title"), eqLawShape))
	c := textTally{}
	checkTextDeck(t, path, c)
	t.Log(c)
	if c["model and ReadBody agree"] != 2 || c["html(read(set(h))) == Normalise(h)"] != 2 {
		t.Errorf("want both bodies to agree and read back as written:%v", c)
	}
}
