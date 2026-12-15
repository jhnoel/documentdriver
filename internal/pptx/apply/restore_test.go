package apply

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// restoreShape is a shape whose stored forms a rewrite would not
// reproduce: no rot or flipH on its transform, an alternative text with
// a newline written &#xA;, an a:noFill with a space before its "/>", a
// zero-width invisible line, and text split in three runs carrying
// proofing state (dirty, err) and an a:endParaRPr, as PowerPoint writes
// them (hunt7 #3 and #4, tdf124457.pptx and bullet-indent.pptx).
const restoreShape = `<p:sp><p:nvSpPr><p:cNvPr id="2" name="Box" descr="a&#xA;b"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>` +
	`<p:spPr><a:xfrm><a:off x="457200" y="457200"/><a:ext cx="2286000" cy="457200"/></a:xfrm>` +
	`<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill /><a:ln w="0"><a:noFill/></a:ln></p:spPr>` +
	`<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn="ctr"/>` +
	`<a:r><a:rPr lang="hu-HU" dirty="0" err="1"/><a:t>Repeat</a:t></a:r>` +
	`<a:r><a:rPr lang="hu-HU" dirty="0"/><a:t> 3 </a:t></a:r>` +
	`<a:r><a:rPr lang="hu-HU" dirty="0" err="1"/><a:t>times</a:t></a:r>` +
	`<a:endParaRPr lang="hu-HU" dirty="0"/></a:p></p:txBody></p:sp>`

// restoreGroup is a group of one shape, whose transform holds a child
// space (a:chOff, a:chExt) besides its box.
const restoreGroup = `<p:grpSp><p:nvGrpSpPr><p:cNvPr id="3" name="Group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>` +
	`<p:grpSpPr><a:xfrm><a:off x="3657600" y="1828800"/><a:ext cx="914400" cy="914400"/>` +
	`<a:chOff x="3657600" y="1828800"/><a:chExt cx="914400" cy="914400"/></a:xfrm></p:grpSpPr>` +
	`<p:sp><p:nvSpPr><p:cNvPr id="4" name="Inner"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>` +
	`<p:spPr><a:xfrm><a:off x="3657600" y="1828800"/><a:ext cx="914400" cy="914400"/></a:xfrm>` +
	`<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:sp></p:grpSp>`

// set returns an object.set op of field at at, its value JSON.
func set(at, field, value string) string {
	return `{"op":"object.set","at":"` + at + `","` + field + `":` + value + `}`
}

// TestNewThenBackWritesNothing: within one plan, a property set to a new
// value and then to the value read showed before writes nothing (R2(b):
// the input's own bytes for that property come back, not a canonical
// form of them), for object.set fields, text.set and slide.set_speaker_notes.
// Each plan's first op alone writes, so each row tests a real change.
func TestNewThenBackWritesNothing(t *testing.T) {
	deck := func() string { return pptxtest.Deck(t, pptxtest.Slide(restoreShape, restoreGroup)) }
	html := shownHTML(t, deck(), "s2")
	for _, c := range []struct {
		name     string
		deck     func() string
		new, old string
	}{
		{"rot", deck, set("slide1/s2", "rot", "30"), set("slide1/s2", "rot", "0")},
		{"flip_h", deck, set("slide1/s2", "flip_h", "true"), set("slide1/s2", "flip_h", "false")},
		{"flip_v", deck, set("slide1/s2", "flip_v", "true"), set("slide1/s2", "flip_v", "false")},
		{"box", deck, set("slide1/s2", "box", "[10,20,30,40]"), set("slide1/s2", "box", "[36,36,180,36]")},
		{"group box", deck, set("slide1/s3", "box", "[10,20,30,40]"), set("slide1/s3", "box", "[288,144,72,72]")},
		{"line", deck, set("slide1/s2", "line", `{"w":3.5,"color":{"hex":"#654321"}}`), set("slide1/s2", "line", `"none"`)},
		{"fill", deck, set("slide1/s2", "fill", `{"hex":"#FF0000"}`), set("slide1/s2", "fill", `"none"`)},
		{"descr", deck, set("slide1/s2", "descr", `"x"`), set("slide1/s2", "descr", `"a\nb"`)},
		{"text.set", deck, `{"op":"text.set","at":"slide1/s2","html":"<p>x</p>"}`,
			`{"op":"text.set","at":"slide1/s2","html":` + strconv.Quote(html) + `}`},
		{"set_notes", func() string { return testdeck.Notes(t) }, `{"op":"slide.set_speaker_notes","at":"slide2","html":"<p>x</p>"}`,
			`{"op":"slide.set_speaker_notes","at":"slide2","html":` + strings.TrimPrefix(slide2Notes, `"speaker_notes":`) + `}`},
	} {
		t.Run(c.name, func(t *testing.T) {
			res, err := Run(c.deck(), []byte(`{"ops":[`+c.new+`]}`), Options{DryRun: true})
			if err != nil {
				t.Fatal(err)
			}
			if len(res.Parts) == 0 {
				t.Fatalf("the new value alone writes nothing: the row tests nothing")
			}
			res, err = Run(c.deck(), []byte(`{"ops":[`+c.new+`,`+c.old+`]}`), Options{DryRun: true})
			if err != nil {
				t.Fatal(err)
			}
			if len(res.Parts) != 0 || len(res.Changed) != 0 {
				t.Errorf("new then back: parts %v, changed %s; want none", res.Parts, res.Changed)
			}
		})
	}
}

// TestNewThenBackKeepsOtherWrites: a property sent back to its input
// value restores the input's bytes only where nothing else the plan
// wrote would go with them: a move made in the same plan stays (rot and
// a move share a:xfrm), and so do a rewritten text and a new name when
// the plan then changes the alternative text, held in the same element
// as the name, and sends it back. The rotation and the alternative text
// then keep the codec's form (rot="0", &#10;): read shows the same,
// the bytes differ.
func TestNewThenBackKeepsOtherWrites(t *testing.T) {
	path := pptxtest.Deck(t, pptxtest.Slide(restoreShape, restoreGroup))
	plan := `{"ops":[{"op":"object.move","at":"slide1/s2","dx":10,"dy":0},` + set("slide1/s2", "rot", "30") + `,` + set("slide1/s2", "rot", "0") + `,` +
		`{"op":"text.set","at":"slide1/s2","html":"<p>new</p>"},` + set("slide1/s2", "name", `"N"`) + `,` + set("slide1/s2", "descr", `"x"`) + `,` + set("slide1/s2", "descr", `"a\nb"`) + `]}`
	if _, err := Run(path, []byte(plan), Options{}); err != nil {
		t.Fatal(err)
	}
	got := string(slideBytes(t, path))
	for _, want := range []string{`<a:off x="584200" y="457200"/>`, `<a:t>new</a:t>`, `name="N"`, `descr="a&#`} {
		if !strings.Contains(got, want) {
			t.Errorf("slide lacks %s:\n%s", want, got)
		}
	}
	if strings.Contains(got, "times") {
		t.Errorf("the text set in the plan was undone:\n%s", got)
	}
}
