package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// The ids, indexes and file names slide.add and slide.duplicate give, on
// decks whose lists hold values no slide or comment has any more.

const (
	addSlide  = `{"ops":[{"op":"slide.add","layout":"slideLayout1"}]}`
	copySlide = `{"ops":[{"op":"slide.duplicate","at":"slide2"}]}`
)

// slidesEdited applies plan to the slides fixture with, in the member each
// key of edits names, the first text replaced by the second (a member the
// deck lacks is added, holding the second), and returns its parts and the
// error.
func slidesEdited(t *testing.T, plan string, edits map[string][2]string) (map[string]string, error) {
	t.Helper()
	parts := deckParts(t, testdeck.SlidesChart(t))
	over := map[string][]byte{}
	for n, e := range edits {
		s, ok := parts["/"+n]
		switch {
		case !ok:
			s = e[1]
		case !strings.Contains(s, e[0]):
			t.Fatalf("%s has no %s", n, e[0])
		default:
			s = strings.ReplaceAll(s, e[0], e[1])
		}
		over[n] = []byte(s)
	}
	path := chartWith(t, over)
	_, err := Run(path, []byte(plan), Options{})
	return deckParts(t, path), err
}

// TestSlideIDsPassTheSections: a new slide's id is above every id the
// slide list and the sections hold, an id with spaces around it and one no
// slide has any more included. When a section lists the largest id there
// is, the new slide has the lowest one neither lists; when the slide list
// holds it, there is none.
func TestSlideIDsPassTheSections(t *testing.T) {
	const pres = "ppt/presentation.xml"
	for _, c := range []struct{ from, to, want string }{
		{`<p14:sldId id="258"/>`, `<p14:sldId id="258"/><p14:sldId id=" 300 "/>`, "301"},
		{`<p:sldId id="259"`, `<p:sldId id=" 270 "`, "271"},
		// Past the largest slide id: no slide's.
		{`<p14:sldId id="258"/>`, `<p14:sldId id="258"/><p14:sldId id="2147483648"/>`, "260"},
		{`<p14:sldId id="258"/>`, `<p14:sldId id="258"/><p14:sldId id="260"/><p14:sldId id="2147483647"/>`, "261"},
	} {
		for _, plan := range []string{addSlide, copySlide} {
			parts, err := slidesEdited(t, plan, map[string][2]string{pres: {c.from, c.to}})
			if err != nil {
				t.Fatal(err)
			}
			for _, entry := range []string{`<p:sldId id="` + c.want + `"`, `<p14:sldId id="` + c.want + `"`} {
				if strings.Count(parts["/"+pres], entry) != 1 {
					t.Errorf("%s: not one %s in\n%s", plan, entry, parts["/"+pres])
				}
			}
		}
	}
	_, err := slidesEdited(t, addSlide, map[string][2]string{pres: {`<p:sldId id="259"`, `<p:sldId id="2147483647"`}})
	if want := "the slide list uses id 2147483647; no slide id above it is left"; err == nil || !strings.Contains(err.Error(), want) {
		t.Errorf("%v, want %s", err, want)
	}
}

// TestCommentIndexesPassThoseInUse: a copied comment's index is above its
// author's lastIdx and above every index the author uses in the deck; with
// none left the copy is refused.
func TestCommentIndexesPassThoseInUse(t *testing.T) {
	const authors, comments = "ppt/commentAuthors.xml", "ppt/comments/comment1.xml"
	for _, c := range []struct{ part, from, to, want string }{
		{authors, `lastIdx="1"`, `lastIdx="0"`, "2"},
		{comments, `idx="1"`, `idx="7"`, "8"},
		{authors, `lastIdx="1"`, `lastIdx="4294967294"`, "4294967295"},
		{comments, `idx="1"`, `idx="4294967296"`, "2"},
	} {
		parts, err := slidesEdited(t, copySlide, map[string][2]string{c.part: {c.from, c.to}})
		if err != nil {
			t.Fatal(err)
		}
		if s := parts["/ppt/comments/comment2.xml"]; !strings.Contains(s, ` idx="`+c.want+`"`) {
			t.Errorf("%s: the copy's comment, want index %s:\n%s", c.to, c.want, s)
		}
		if s := parts["/"+authors]; !strings.Contains(s, `lastIdx="`+c.want+`"`) {
			t.Errorf("%s: want lastIdx %s:\n%s", c.to, c.want, s)
		}
	}
	// Two copies of one plan do not share an index either.
	twice := `{"ops":[{"op":"slide.duplicate","at":"slide2"},{"op":"slide.duplicate","at":"slide2"}]}`
	parts, err := slidesEdited(t, twice, map[string][2]string{authors: {`lastIdx="1"`, `lastIdx="0"`}})
	if s := parts["/ppt/comments/comment3.xml"]; err != nil || !strings.Contains(s, ` idx="3"`) {
		t.Errorf("second copy: %v\n%s", err, s)
	}
	for _, last := range []string{"4294967295", "9223372036854775807"} {
		_, err := slidesEdited(t, copySlide, map[string][2]string{authors: {`lastIdx="1"`, `lastIdx="` + last + `"`}})
		if want := "comment author 0 has no index left for the copied comments"; err == nil || !strings.Contains(err.Error(), want) {
			t.Errorf("%s: %v, want %s", last, err, want)
		}
	}
}

// TestSlideFilesAreFreeInEveryFolder: a new slide's file name is no slide's
// in any folder, nor that of a slide the plan deleted: the address, the
// file name alone, stays one slide's.
func TestSlideFilesAreFreeInEveryFolder(t *testing.T) {
	// slide4 as /ppt/extra/slide5.xml
	base := deckParts(t, testdeck.SlidesChart(t))
	moved := map[string][2]string{
		"ppt/extra/slide5.xml":             {"", base["/ppt/slides/slide4.xml"]},
		"ppt/extra/_rels/slide5.xml.rels":  {"", base["/ppt/slides/_rels/slide4.xml.rels"]},
		"ppt/_rels/presentation.xml.rels":  {"slides/slide4.xml", "extra/slide5.xml"},
		"[Content_Types].xml":              {`PartName="/ppt/slides/slide4.xml"`, `PartName="/ppt/extra/slide5.xml"`},
		"ppt/slides/_rels/slide3.xml.rels": {"slide4.xml", "slide1.xml"},
	}
	for _, op := range []string{`{"op":"slide.add","layout":"slideLayout1"}`, `{"op":"slide.duplicate","at":"slide2"}`} {
		parts, err := slidesEdited(t, `{"ops":[`+op+`,`+op+`]}`, moved)
		if err != nil {
			t.Fatal(err)
		}
		rels := parts["/ppt/_rels/presentation.xml.rels"]
		if strings.Contains(rels, "slides/slide5.xml") || strings.Count(rels, "slides/slide6.xml") != 1 || strings.Count(rels, "slides/slide7.xml") != 1 {
			t.Errorf("%s: want slide6 and slide7 new:\n%s", op, rels)
		}
		parts, err = slidesEdited(t, `{"ops":[{"op":"slide.delete","at":"slide5"},`+op+`]}`, moved)
		if rels := parts["/ppt/_rels/presentation.xml.rels"]; err != nil || strings.Contains(rels, "slide5.xml") {
			t.Errorf("%s after a delete: %v\n%s", op, err, rels)
		}
	}
}
