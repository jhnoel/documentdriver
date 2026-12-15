package apply

import (
	"fmt"
	"math/rand/v2"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
)

// lawShapeTexts returns every top-level object of the deck at path that
// read shows html for, slide by slide in paint order, each addressed as
// slide1/s5 with its html as read shows it. A slide that cannot be read
// is skipped.
func lawShapeTexts(path string) ([]laws.Value[string], error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return nil, err
	}
	var out []laws.Value[string]
	for _, part := range d.Slides {
		s, err := d.ReadSlide(part)
		if err != nil {
			continue
		}
		for _, o := range s.Objects {
			if o.Text == nil {
				continue
			}
			out = append(out, laws.Value[string]{Target: laws.Target{Part: part, Addr: s.Name + "/" + o.ID}, V: o.Text.HTML})
		}
	}
	return out, nil
}

// lawOwnsShape reports whether unit e is the object a shape target
// names (slide1/s5: an object, in any mc:AlternateContent branch, whose
// cNvPr id is 5).
func lawOwnsShape(t laws.Target, e *tree.Node) bool {
	nv := nvOf(e)
	if nv == nil {
		return false
	}
	c := derive.Child(nv, derive.PML, "cNvPr")
	if c == nil {
		return false
	}
	id, _ := c.Attr("id")
	return "s"+id == t.Addr[strings.LastIndex(t.Addr, "/")+1:]
}

// shapeTextSuite is the shape text suite: text.set at every object read
// shows html for, its value the html, varied by a paragraph of new text
// added after the object's own (so that a paragraph holding content HTML
// does not show, such as an equation, stays).
func shapeTextSuite() *laws.Suite[string] {
	return &laws.Suite[string]{
		Name: "shape text",
		Read: lawShapeTexts,
		Show: func(v string) string { return v },
		Set:  func(t laws.Target, v string) laws.Op { return lawTextSet(t.Addr, v) },
		Vary: func(rng *rand.Rand, _ laws.Target, cur string) string {
			return cur + fmt.Sprintf("<p>law %d</p>", rng.IntN(10000))
		},
		Apply:   lawPlanApply,
		Refused: lawCellRefused,
		Units:   edit.Units(),
		Owns:    lawOwnsShape,
		Fail:    func() laws.Op { return lawTextSet("slide1/s999999", "<p>x</p>") },
	}
}

// mcShape wraps a shape's choice and fallback markup in an object-level
// mc:AlternateContent whose choice requires a14, declaring the
// namespaces both use, as PowerPoint writes an equation shape.
func mcShape(choice, fallback string) string {
	return `<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main">` +
		`<mc:Choice Requires="a14">` + choice + `</mc:Choice><mc:Fallback>` + fallback + `</mc:Fallback></mc:AlternateContent>`
}

// textBox returns a text box with id, extra markup at the end of its
// p:spPr, and the given p:txBody.
func textBox(id, spPr, body string) string {
	return fmt.Sprintf(`<p:sp><p:nvSpPr><p:cNvPr id="%s" name="TextBox %s"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>`+
		`<p:spPr><a:xfrm><a:off x="457200" y="1371600"/><a:ext cx="2583656" cy="619337"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>%s</p:spPr>%s</p:sp>`, id, id, spPr, body)
}

// mcTextSlide returns a slide with a plain shape s2 and the two shape
// classes whose mc:AlternateContent branches show different text,
// reduced from corpus decks:
//
//   - s3, an equation (Apache POI stress013.pptx slide5 s34; also
//     LibreOffice's import-mce.pptx slide1 s5 and tdf129372.pptx slide1
//     s4): the a14 choice holds the equation in its paragraph (read
//     shows an empty paragraph), the fallback (a picture fill in the deck) holds one
//     transparent space;
//   - s4, pandoc's equations.pptx slide2 s3: a choice and a fallback
//     holding different text.
func mcTextSlide() []byte {
	math := `<p:txBody><a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" rtlCol="0"><a:spAutoFit/></a:bodyPr><a:lstStyle/><a:p><a:pPr/>` +
		`<a14:m><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMathParaPr><m:jc m:val="centerGroup"/></m:oMathParaPr><m:oMath>` +
		`<m:r><a:rPr lang="en-US" i="1"><a:latin typeface="Cambria Math"/></a:rPr><m:t>𝑥</m:t></m:r><m:r><a:rPr lang="en-US" i="1"><a:latin typeface="Cambria Math"/></a:rPr><m:t>+1</m:t></m:r>` +
		`</m:oMath></m:oMathPara></a14:m><a:endParaRPr lang="en-US" sz="3600" dirty="0"/></a:p></p:txBody>`
	picture := `<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"><a:noFill/></a:rPr><a:t> </a:t></a:r></a:p></p:txBody>`
	// The fallback's picture fill is left out: its image relationship
	// is not part of the fixture.
	blip := `<a:noFill/>`
	text := func(s string) string {
		return `<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr lvl="0" indent="0" marL="0"><a:buNone/></a:pPr><a:r><a:rPr/><a:t>` + s + `</a:t></a:r></a:p></p:txBody>`
	}
	return pptxtest.Slide(
		pptxtest.Shape(2, "Title"),
		mcShape(textBox("3", "<a:noFill/>", math), textBox("3", blip, picture)),
		mcShape(textBox("4", "", text("From the unsupported choice")), textBox("4", "", text("From the fallback"))),
	)
}

// TestLawsShapeTextBranches runs the shape text suite on shapes whose
// mc:AlternateContent branches show different text: identity (read's
// html sent back writes nothing, the other branch included), read after
// write, untargeted bytes, atomicity and sequencing.
func TestLawsShapeTextBranches(t *testing.T) {
	var rep laws.Report
	shapeTextSuite().Check(t, pptxtest.Deck(t, mcTextSlide()), 71, &rep)
	if rep.Targets != 3 || rep.IdentityPlans != 1 || rep.InverseOK != 3 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
		t.Errorf("laws exercised too little: %s", rep.String())
	}
	t.Log(rep.String())
}
