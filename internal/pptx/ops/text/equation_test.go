package text

import (
	"errors"
	"strings"
	"testing"
)

// The equations of eqBody, reduced from pandoc's
// test/pptx-reader/equations.pptx slide1 (an inline equation between
// runs, then a display equation in a paragraph of its own).
const (
	eqInline  = `<a14:m><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath></a14:m>`
	eqDisplay = `<a14:m><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:r><m:t>E</m:t></m:r><m:r><m:t>=</m:t></m:r><m:r><m:t>m</m:t></m:r></m:oMath></m:oMathPara></a14:m>`
	eqBody    = `<p:txBody><a:bodyPr/><a:lstStyle/>` +
		`<a:p><a:r><a:rPr lang="en-US"/><a:t>The mean is </a:t></a:r>` + eqInline + `<a:r><a:rPr lang="en-US"/><a:t> here.</a:t></a:r></a:p>` +
		`<a:p><a:pPr algn="ctr"/>` + eqDisplay + `<a:endParaRPr lang="en-US"/></a:p>` +
		`<a:p><a:r><a:rPr lang="en-US"/><a:t>After.</a:t></a:r></a:p></p:txBody>`
)

// eqPH is the placeholder read shows for equation n of the shape
// slide1/s3.
func eqPH(n string) string {
	return `<opaque data-ref="slide1/s3/equation:` + n + `" data-kind="equation"></opaque>`
}

// eqHTML is what read shows of eqBody at slide1/s3.
var eqHTML = `<p lang="en-US">The mean is ` + eqPH("1") + ` here.</p>` +
	`<p style="text-align:center">` + eqPH("2") + `</p><p lang="en-US">After.</p>`

func TestEquationRead(t *testing.T) {
	f := newFake(t, sp(eqBody))
	if got := RenderAt(ReadBody(f.body(0)), "slide1/s3"); got != eqHTML {
		t.Errorf("read:\n got %s\nwant %s", got, eqHTML)
	}
	if got, want := Render(ReadBody(f.body(0))), strings.ReplaceAll(eqHTML, "slide1/s3/", ""); got != want {
		t.Errorf("read without an address:\n got %s\nwant %s", got, want)
	}
	if _, err := Parse(eqHTML); err != nil {
		t.Errorf("read's html does not parse: %v", err)
	}
}

// TestEquationParseAt: read's html of the text at an address parses
// back, under that address, to the body ReadBody reads; a data-ref under
// another address is not taken as one of its equations.
func TestEquationParseAt(t *testing.T) {
	f := newFake(t, sp(eqBody))
	read := ReadBody(f.body(0))
	b, err := ParseAt(eqHTML, "slide1/s3")
	if err != nil {
		t.Fatal(err)
	}
	if !Equal(b, read) {
		t.Errorf("ParseAt(read's html) shows\n%s\nReadBody\n%s", Render(b), Render(read))
	}
	if got := RenderAt(b, "slide1/s3"); got != eqHTML {
		t.Errorf("RenderAt(ParseAt(h)):\n got %s\nwant %s", got, eqHTML)
	}
	other, err := ParseAt(eqHTML, "slide1/s4")
	if err != nil {
		t.Fatal(err)
	}
	if Equal(other, read) {
		t.Errorf("another shape's equations read as this one's: %s", Render(other))
	}
}

func TestEquationIdentity(t *testing.T) {
	f := newFake(t, sp(eqBody))
	if err := SetAt(f, eqHTML, nil, "slide1/s3", nil); err != nil {
		t.Fatal(err)
	}
	if f.replaces != 0 {
		t.Errorf("read's html sent back wrote: %s", f.xml(0))
	}
}

func TestEquationMove(t *testing.T) {
	f := newFake(t, sp(eqBody))
	// Within its paragraph: after the text.
	h := `<p lang="en-US">The mean is  here.` + eqPH("1") + `</p>` +
		`<p style="text-align:center">` + eqPH("2") + `</p><p lang="en-US">After.</p>`
	if err := SetAt(f, h, nil, "slide1/s3", nil); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(f.xml(0), `<a:t>The mean is  here.</a:t></a:r>`+eqInline+`</a:p>`) {
		t.Errorf("inline move: %s", f.xml(0))
	}
	if !strings.Contains(f.xml(0), eqDisplay) {
		t.Errorf("display equation lost: %s", f.xml(0))
	}
	// Across paragraphs: the display equation joins the last paragraph,
	// its own goes.
	h = `<p lang="en-US">The mean is  here.` + eqPH("1") + `</p><p lang="en-US">After.` + eqPH("2") + `</p>`
	if err := SetAt(f, h, nil, "slide1/s3", nil); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(f.xml(0), `<a:t>After.</a:t></a:r>`+eqDisplay+`</a:p></p:txBody>`) {
		t.Errorf("move across paragraphs: %s", f.xml(0))
	}
	if got, want := RenderAt(ReadBody(f.body(0)), "slide1/s3"), `<p lang="en-US">The mean is  here.`+eqPH("1")+`</p><p lang="en-US">After.`+eqPH("2")+`</p>`; got != want {
		t.Errorf("read after move:\n got %s\nwant %s", got, want)
	}
	// Two equations swapped keep their own bytes.
	f = newFake(t, sp(eqBody))
	h = `<p lang="en-US">The mean is ` + eqPH("2") + ` here.</p>` +
		`<p style="text-align:center">` + eqPH("1") + `</p><p lang="en-US">After.</p>`
	if err := SetAt(f, h, nil, "slide1/s3", nil); err != nil {
		t.Fatal(err)
	}
	if x := f.xml(0); !strings.Contains(x, `The mean is </a:t></a:r>`+eqDisplay) || !strings.Contains(x, `<a:pPr algn="ctr"/>`+eqInline) {
		t.Errorf("swap: %s", x)
	}
}

func TestEquationDelete(t *testing.T) {
	f := newFake(t, sp(eqBody))
	h := `<p lang="en-US">The mean is  here.</p><p lang="en-US">After.</p>`
	// Left out without delete: refused, naming both.
	err := SetAt(f, h, nil, "slide1/s3", nil)
	var miss *MissingError
	if !errors.As(err, &miss) || strings.Join(miss.Refs, " ") != "slide1/s3/equation:1 slide1/s3/equation:2" {
		t.Fatalf("left out: %v", err)
	}
	if f.replaces != 0 {
		t.Error("a refused set wrote")
	}
	if err := SetAt(f, h, nil, "slide1/s3", []string{"slide1/s3/equation:2", "slide1/s3/equation:1"}); err != nil {
		t.Fatal(err)
	}
	if x := f.xml(0); strings.Contains(x, "a14:m") {
		t.Errorf("deleted equations remain: %s", x)
	}
	if got := RenderAt(ReadBody(f.body(0)), "slide1/s3"); got != h {
		t.Errorf("read after delete: %s", got)
	}
}

func TestEquationRefs(t *testing.T) {
	for _, c := range []struct {
		name, html string
		del        []string
		where      int // RefError.Delete: -1 html, else the delete index
	}{
		{"past the last", strings.Replace(eqHTML, "equation:2", "equation:3", 1), nil, -1},
		{"another shape", strings.Replace(eqHTML, "slide1/s3/equation:2", "slide1/s4/equation:2", 1), nil, -1},
		{"twice", strings.Replace(eqHTML, eqPH("2"), eqPH("1"), 1), nil, -1},
		{"delete names nothing", eqHTML, []string{"slide1/s3/equation:9"}, 0},
		{"delete of one sent back", eqHTML, []string{"slide1/s3/equation:1"}, 0},
		{"delete twice", strings.Replace(eqHTML, eqPH("2"), "", 1), []string{"slide1/s3/equation:2", "slide1/s3/equation:2"}, 1},
	} {
		f := newFake(t, sp(eqBody))
		err := SetAt(f, c.html, nil, "slide1/s3", c.del)
		var re *RefError
		if !errors.As(err, &re) || re.Delete != c.where {
			t.Errorf("%s: %v", c.name, err)
		}
		if f.replaces != 0 {
			t.Errorf("%s: wrote", c.name)
		}
	}
}

func TestEquationParse(t *testing.T) {
	for _, h := range []string{
		`<p><opaque data-kind="equation"></opaque></p>`,
		`<p><opaque data-ref="slide1/s3/field:0"></opaque></p>`,
		`<p><opaque data-ref="slide1/s3/equation:0"></opaque></p>`,
		`<p><opaque data-ref="slide1/s3/equation:01"></opaque></p>`,
		`<p><opaque data-ref="slide1/s3/equation:1" data-x="1"></opaque></p>`,
		`<p><opaque data-ref="slide1/s3/equation:1">x</opaque></p>`,
		`<p><b><opaque data-ref="slide1/s3/equation:1"></opaque></b></p>`,
	} {
		if _, err := Parse(h); !errors.Is(err, ErrGrammar) {
			t.Errorf("%s: %v", h, err)
		}
	}
	// data-kind is derived: any value is ignored; the empty-element form
	// is accepted.
	for _, h := range []string{
		`<p><opaque data-ref="equation:1" data-kind="other"></opaque></p>`,
		`<p><opaque data-ref="slide1/s3/equation:1"/></p>`,
	} {
		if _, err := Parse(h); err != nil {
			t.Errorf("%s: %v", h, err)
		}
	}
}

// TestPictureFallback: a version PowerPoint filled with a picture of the
// text is never written: not by text.set or text.replace, and an edit it
// cannot follow is refused. One with a picture fill and visible text is
// no picture of it.
func TestPictureFallback(t *testing.T) {
	choice := sp(`<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Area is </a:t></a:r>` + eqDisplay + `</a:p></p:txBody>`)
	fill := func(text string) string {
		s := sp(`<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"><a:noFill/></a:rPr><a:t>` + text + `</a:t></a:r></a:p></p:txBody>`)
		return strings.Replace(s, "<p:spPr/>", `<p:spPr><a:blipFill><a:blip/></a:blipFill></p:spPr>`, 1)
	}
	picture := fill("\u00a0")
	f := newFake(t, choice, picture)
	if !PictureFallback(f) || PictureFallback(newFake(t, choice, fill("Area is x"))) || PictureFallback(newFake(t, sp(diagramBody), picture)) {
		t.Error("PictureFallback")
	}
	if err := SetAt(f, "<p>Volume is "+eqPH("1")+" now</p>", nil, "slide1/s3", nil); err != nil {
		t.Fatal(err)
	}
	if got := RenderAt(ReadBody(f.body(0)), "slide1/s3"); got != "<p>Volume is "+eqPH("1")+" now</p>" {
		t.Errorf("choice: %s", got)
	}
	if f.xml(1) != picture {
		t.Errorf("the picture version was written: %s", f.xml(1))
	}
	if n, err := ReplaceText(f, "Volume", "Mass", false, 0); err != nil || n != 1 {
		t.Errorf("replace: %d, %v", n, err)
	}
	if got := RenderAt(ReadBody(f.body(0)), "slide1/s3"); got != "<p>Mass is "+eqPH("1")+" now</p>" || f.xml(1) != picture {
		t.Errorf("after replace: %s\n%s", got, f.xml(1))
	}
	// A version that shows other text still has to hold the match.
	if _, err := ReplaceText(newFake(t, choice, fill("x")), "Area", "Mass", false, 0); !errors.Is(err, ErrNoMatch) {
		t.Errorf("replace, other text: %v", err)
	}
	if err := SetAt(f, "<p>none</p>", nil, "slide1/s3", []string{"slide1/s3/equation:1"}); !errors.Is(err, ErrUnsupported) {
		t.Errorf("delete: %v", err)
	}
}

// TestEquationFallback: an a14 choice with the equation and a fallback
// without it, which holds text and no picture. The fallback can follow
// text edits that keep the equations where they are, not a move or a
// delete.
func TestEquationFallback(t *testing.T) {
	choice := sp(`<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr/>` + eqDisplay + `<a:endParaRPr lang="en-US"/></a:p></p:txBody>`)
	picture := sp(`<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"><a:noFill/></a:rPr><a:t> </a:t></a:r></a:p></p:txBody>`)
	f := newFake(t, choice, picture)
	read := RenderAt(ReadBody(f.body(0)), "slide1/s3")
	if err := SetAt(f, read, nil, "slide1/s3", nil); err != nil || f.replaces != 0 {
		t.Fatalf("identity: %v, wrote %v", err, f.replaces != 0)
	}
	if err := SetAt(f, read+"<p>Note</p>", nil, "slide1/s3", nil); err != nil {
		t.Fatalf("added paragraph: %v", err)
	}
	if got := RenderAt(ReadBody(f.body(0)), "slide1/s3"); got != read+"<p>Note</p>" {
		t.Errorf("choice: %s", got)
	}
	if got := Render(ReadBody(f.body(1))); got != "<p></p><p>Note</p>" {
		t.Errorf("fallback: %s", got)
	}
	// Text before the equation, and the equation in another paragraph:
	// its picture still shows the equations, in their order.
	if err := SetAt(f, `<p>Before `+eqPH("1")+`</p><p>Note</p>`, nil, "slide1/s3", nil); err != nil {
		t.Fatalf("text before the equation: %v", err)
	}
	if got := Render(ReadBody(f.body(1))); got != "<p>Before </p><p>Note</p>" {
		t.Errorf("fallback: %s", got)
	}
	// A delete or a reorder would leave the picture showing equations the
	// choice no longer has, or in another order.
	for _, c := range []struct {
		choice, html string
		del          []string
	}{
		{choice, "<p>Note</p>", []string{"slide1/s3/equation:1"}},
		{sp(eqBody), strings.NewReplacer(eqPH("1"), eqPH("2"), eqPH("2"), eqPH("1")).Replace(eqHTML), nil},
	} {
		f := newFake(t, c.choice, picture)
		if err := SetAt(f, c.html, nil, "slide1/s3", c.del); !errors.Is(err, ErrUnsupported) {
			t.Errorf("%s: %v", c.html, err)
		}
		if f.replaces != 0 {
			t.Errorf("%s: wrote", c.html)
		}
	}
	// A branch holding the same equations follows every edit.
	f = newFake(t, choice, choice)
	h := `<p>Before ` + eqPH("1") + `</p>`
	if err := SetAt(f, h, nil, "slide1/s3", nil); err != nil {
		t.Fatal(err)
	}
	if f.xml(0) != f.xml(1) {
		t.Errorf("branches differ:\n%s\n%s", f.xml(0), f.xml(1))
	}
}

func TestEquationReplace(t *testing.T) {
	f := newFake(t, sp(eqBody))
	if _, err := ReplaceText(f, "is  here", "x", false, 0); !errors.Is(err, ErrNoMatch) {
		t.Errorf("text around an equation matched as if adjacent: %v", err)
	}
	if _, err := ReplaceText(f, "is ￼ here", "x", false, 0); !errors.Is(err, ErrCrossing) {
		t.Errorf("across an equation: %v", err)
	}
	if _, err := ReplaceText(f, "mean", "median", false, 0); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(f.xml(0), `<a:t>The median is </a:t></a:r>`+eqInline) {
		t.Errorf("%s", f.xml(0))
	}
}
