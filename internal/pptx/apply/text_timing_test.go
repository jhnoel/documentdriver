package apply

import (
	"bytes"
	"fmt"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
)

// timedSlide is a slide whose shape s2 holds a paragraph per text, with
// an animation of each paragraph range ("st end") of it, and one of
// another shape's paragraph 1.
func timedSlide(texts, ranges []string, shapes ...string) []byte {
	one := `<a:p><a:r><a:rPr lang="en-US"/><a:t>%s</a:t></a:r></a:p>`
	var paras strings.Builder
	for _, s := range texts {
		fmt.Fprintf(&paras, one, s)
	}
	shape := strings.Replace(pptxtest.Shape(2, "@"), fmt.Sprintf(one, "@"), paras.String(), 1)
	slide := string(pptxtest.Slide(append([]string{shape}, shapes...)...))
	return []byte(strings.Replace(slide, "</p:sld>", timing(ranges)+"</p:sld>", 1))
}

// timing is the p:timing of timedSlide.
func timing(ranges []string) string {
	target := `<p:spTgt spid="%s"><p:txEl><p:pRg st="%s" end="%s"/></p:txEl></p:spTgt>`
	s := "<p:timing><p:tnLst>" + fmt.Sprintf(target, "9", "1", "1")
	for _, r := range ranges {
		st, end, _ := strings.Cut(r, " ")
		s += fmt.Sprintf(target, "2", st, end)
	}
	return s + "</p:tnLst></p:timing>"
}

// setLetters is the operation op giving slide1/s2 a paragraph for each
// letter of texts, as read shows timedSlide's.
func setLetters(op, texts string) string {
	html := ""
	for _, c := range texts {
		html += `<p lang=\"en-US\">` + string(c) + `</p>`
	}
	return `{"op":"` + op + `","at":"slide1/s2","html":"` + html + `"}`
}

// TestTextFollowsAnimations: an animation of paragraphs that text.set (and
// object.set html) keeps side by side names them where they are after it;
// where that is not certain for one of the shape's animations the timing
// tree stays as it is.
func TestTextFollowsAnimations(t *testing.T) {
	abc := []string{"a", "b", "c"}
	for _, c := range []struct {
		name          string
		texts, ranges []string
		to            string // a letter for each paragraph
		want          []string
		shapes        []string
	}{
		{"a new first paragraph", abc, []string{"2 2", "0 1"}, "nabc", []string{"3 3", "1 2"}, nil},
		{"the first gone", abc, []string{"1 2"}, "bc", []string{"0 1"}, nil},
		{"a new last paragraph", abc, []string{"2 2"}, "abcn", []string{"2 2"}, nil},
		{"the paragraph gone", abc, []string{"2 2"}, "na", []string{"2 2"}, nil},
		{"one of two gone", abc, []string{"0 0", "2 2"}, "bc", []string{"0 0", "2 2"}, nil},
		{"the range parted", abc, []string{"0 1"}, "naxbc", []string{"0 1"}, nil},
		{"one of two alike gone", []string{"x", "a", "a"}, []string{"1 1"}, "nxa", []string{"1 1"}, nil},
		{"two alike kept", []string{"a", "a"}, []string{"1 1"}, "naa", []string{"2 2"}, nil},
		{"past the last paragraph", abc, []string{"3 3"}, "nabc", []string{"3 3"}, nil},
		{"an id two shapes share", abc, []string{"2 2"}, "nabc", []string{"2 2"}, []string{pptxtest.Shape(2, "twin")}},
	} {
		for _, op := range []string{"text.set", "object.set"} {
			path := pptxtest.Deck(t, timedSlide(c.texts, c.ranges, c.shapes...))
			if _, err := Run(path, []byte(`{"ops":[`+setLetters(op, c.to)+`]}`), Options{}); err != nil {
				t.Fatalf("%s, %s: %v", c.name, op, err)
			}
			if got := deckParts(t, path)["/ppt/slides/slide1.xml"]; !strings.Contains(got, timing(c.want)) {
				t.Errorf("%s, %s: want %v in\n%s", c.name, op, c.want, got)
			}
		}
	}
	// Equations are numbered anew after a write: which paragraph with one is
	// which is not certain, so an animation of it stays; one of another
	// paragraph follows.
	sum := func(x string) string {
		return `<a:p><a14:m xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>` + x + `</m:t></m:r></m:oMath></a14:m></a:p>`
	}
	const plan = `{"ops":[{"op":"text.set","at":"slide1/s2","delete":["slide1/s2/equation:1"],"html":"<p lang=\"en-US\">m</p><p lang=\"en-US\">n</p><p><opaque data-ref=\"slide1/s2/equation:2\" data-kind=\"equation\"></opaque></p><p lang=\"en-US\">c</p>"}]}`
	for _, c := range []struct{ was, want string }{{"0 0", "0 0"}, {"1 1", "1 1"}, {"2 2", "3 3"}} {
		slide := string(timedSlide([]string{"c"}, []string{c.was}))
		slide = strings.Replace(slide, "<a:p>", sum("X")+sum("Y")+"<a:p>", 1)
		path := pptxtest.Deck(t, []byte(slide))
		if _, err := Run(path, []byte(plan), Options{}); err != nil {
			t.Fatal(err)
		}
		if got := deckParts(t, path)["/ppt/slides/slide1.xml"]; !strings.Contains(got, timing([]string{c.want})) {
			t.Errorf("equations, %s: want %s in\n%s", c.was, c.want, got)
		}
	}
	// A text sent back to what it was, and one sent as it is, write nothing.
	back := setLetters("text.set", "abc")
	for _, plan := range []string{back, setLetters("text.set", "nabc") + "," + back} {
		path := pptxtest.Deck(t, timedSlide(abc, []string{"1 2"}))
		before := fileBytes(t, path)
		res, err := Run(path, []byte(`{"ops":[`+plan+`]}`), Options{})
		if err != nil || len(res.Parts) != 0 || !bytes.Equal(fileBytes(t, path), before) {
			t.Errorf("%s: %v, %+v", plan, err, res)
		}
	}
}
