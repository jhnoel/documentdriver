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
// slide has any more included.
func TestSlideIDsPassTheSections(t *testing.T) {
	const pres = "ppt/presentation.xml"
	for _, c := range []struct{ from, to, want string }{
		{`<p14:sldId id="258"/>`, `<p14:sldId id="258"/><p14:sldId id=" 300 "/>`, "301"},
		{`<p:sldId id="259"`, `<p:sldId id=" 270 "`, "271"},
		// Past the largest slide id: no slide's.
		{`<p14:sldId id="258"/>`, `<p14:sldId id="258"/><p14:sldId id="2147483648"/>`, "260"},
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
	_, err := slidesEdited(t, addSlide, map[string][2]string{pres: {`<p14:sldId id="258"/>`, `<p14:sldId id="258"/><p14:sldId id="2147483647"/>`}})
	if want := "the sections (p14:sectionLst) list id 2147483647; no slide id above it is left"; err == nil || !strings.Contains(err.Error(), want) {
		t.Errorf("%v, want %s", err, want)
	}
}
