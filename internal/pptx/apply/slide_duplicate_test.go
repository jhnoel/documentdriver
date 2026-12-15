package apply

import (
	"errors"
	"os"
	"regexp"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// slide.duplicate end to end through Run, on the four-slide fixture with
// a chart on slide4 (testdeck.SlidesChart): what it copies, shares,
// renumbers and reports, where the copy goes, and each refusal.

// chartWith is the chart fixture with the zip members over replaced.
func chartWith(t *testing.T, over map[string][]byte) string {
	t.Helper()
	all := map[string][]byte{}
	for n, b := range deckParts(t, testdeck.SlidesChart(t)) {
		all[strings.TrimPrefix(n, "/")] = []byte(b)
	}
	for n, b := range over {
		all[n] = b
	}
	return testdeck.MinimalWith(t, all)
}

// runChart applies plan to a fresh chart fixture (with over applied, if
// any) and returns the deck, its parts before, the result and the error.
func runChart(t *testing.T, plan string, over map[string][]byte, opt Options) (string, map[string]string, *Result, error) {
	t.Helper()
	path := testdeck.SlidesChart(t)
	if over != nil {
		path = chartWith(t, over)
	}
	before := deckParts(t, path)
	res, err := Run(path, []byte(plan), opt)
	return path, before, res, err
}

// creationID finds a16:creationId and p14:creationId values.
var creationID = regexp.MustCompile(`creationId [^>]*?(?:id|val)="([^"]*)"`)

// TestSlideDuplicate: slide2 is copied to slide5 right after it, in its
// section, with its own notes slide (pointing at slide5), comments
// (renumbered after the author's lastIdx, which rises) and tags; the
// pictures and layout are shared. slide4's chart and its embedded
// workbook are copied, the chart's relationship following, and the
// creation ids are new. Every part of the input but the presentation,
// its relationships, the content types and the comment authors is
// unchanged, and changed lists each copy as read lists it.
func TestSlideDuplicate(t *testing.T) {
	path, before, res, err := runChart(t, `{"ops":[{"op":"slide.duplicate","at":"slide2"},{"op":"slide.duplicate","at":"slide4"}]}`, nil, Options{})
	if err != nil {
		t.Fatal(err)
	}
	after := deckParts(t, path)
	if got := slideOrder(t, path); got != "slide1 slide2 slide5 slide3 slide4 slide6" {
		t.Errorf("slides %s", got)
	}
	pres := after["/ppt/presentation.xml"]
	if !strings.Contains(pres, `<p:sldIdLst><p:sldId id="256" r:id="rId2"/><p:sldId id="257" r:id="rId4"/><p:sldId id="260" r:id="rId11"/><p:sldId id="258" r:id="rId5"/><p:sldId id="259" r:id="rId6"/><p:sldId id="261" r:id="rId12"/></p:sldIdLst>`) {
		t.Errorf("slide list:\n%s", pres)
	}
	if got := sections(pres); got != "Intro: 256 257 260; Body: 258; End: 259 261" {
		t.Errorf("sections %s", got)
	}
	if !strings.Contains(pres, `<p:sldLst><p:sld r:id="rId4"/><p:sld r:id="rId2"/></p:sldLst>`) {
		t.Error("the custom show changed")
	}
	if r := after["/ppt/_rels/presentation.xml.rels"]; !strings.Contains(r, `<Relationship Id="rId11" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide5.xml"/><Relationship Id="rId12" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide6.xml"/>`) {
		t.Errorf("presentation relationships: %s", r)
	}
	// Each new part and what it holds.
	for n, want := range map[string]string{
		"/ppt/slides/slide5.xml": before["/ppt/slides/slide2.xml"],
		"/ppt/slides/_rels/slide5.xml.rels": strings.NewReplacer("notesSlide1", "notesSlide2", "comment1", "comment2", "tag1", "tag2").
			Replace(before["/ppt/slides/_rels/slide2.xml.rels"]),
		"/ppt/notesSlides/notesSlide2.xml":                before["/ppt/notesSlides/notesSlide1.xml"],
		"/ppt/notesSlides/_rels/notesSlide2.xml.rels":     strings.Replace(before["/ppt/notesSlides/_rels/notesSlide1.xml.rels"], "slide2.xml", "slide5.xml", 1),
		"/ppt/comments/comment2.xml":                      strings.Replace(before["/ppt/comments/comment1.xml"], `idx="1"`, `idx="2"`, 1),
		"/ppt/tags/tag2.xml":                              before["/ppt/tags/tag1.xml"],
		"/ppt/slides/_rels/slide6.xml.rels":               strings.Replace(before["/ppt/slides/_rels/slide4.xml.rels"], "chart1.xml", "chart2.xml", 1),
		"/ppt/charts/chart2.xml":                          before["/ppt/charts/chart1.xml"],
		"/ppt/charts/_rels/chart2.xml.rels":               strings.Replace(before["/ppt/charts/_rels/chart1.xml.rels"], "Worksheet.xlsx", "Worksheet1.xlsx", 1),
		"/ppt/embeddings/Microsoft_Excel_Worksheet1.xlsx": before["/ppt/embeddings/Microsoft_Excel_Worksheet.xlsx"],
		"/ppt/commentAuthors.xml":                         strings.Replace(before["/ppt/commentAuthors.xml"], `lastIdx="1"`, `lastIdx="2"`, 1),
	} {
		if got, ok := after[n]; !ok || got != want {
			t.Errorf("%s:\n%s\nwant\n%s", n, got, want)
		}
	}
	// slide6 is slide4 with new creation ids.
	s4, s6 := before["/ppt/slides/slide4.xml"], after["/ppt/slides/slide6.xml"]
	old, cur := creationID.FindAllStringSubmatch(s4, -1), creationID.FindAllStringSubmatch(s6, -1)
	if len(old) != 3 || len(cur) != 3 {
		t.Fatalf("creation ids %v / %v", old, cur)
	}
	for i := range old {
		if old[i][1] == cur[i][1] {
			t.Errorf("creation id %s kept", old[i][1])
		}
		s6 = strings.Replace(s6, cur[i][1], old[i][1], 1)
	}
	if s6 != s4 {
		t.Errorf("slide6 differs from slide4 beyond creation ids:\n%s", s6)
	}
	// Nothing else in the package is new: media and the layout are
	// shared.
	var added []string
	for n := range after {
		if _, ok := before[n]; !ok {
			added = append(added, n)
		}
	}
	slices.Sort(added)
	if got := strings.Join(added, " "); got != "/ppt/charts/_rels/chart2.xml.rels /ppt/charts/chart2.xml /ppt/comments/comment2.xml /ppt/embeddings/Microsoft_Excel_Worksheet1.xlsx "+
		"/ppt/notesSlides/_rels/notesSlide2.xml.rels /ppt/notesSlides/notesSlide2.xml /ppt/slides/_rels/slide5.xml.rels /ppt/slides/_rels/slide6.xml.rels "+
		"/ppt/slides/slide5.xml /ppt/slides/slide6.xml /ppt/tags/tag2.xml" {
		t.Errorf("new parts %s", got)
	}
	may := map[string]bool{"/ppt/presentation.xml": true, "/ppt/_rels/presentation.xml.rels": true, "/[Content_Types].xml": true, "/ppt/commentAuthors.xml": true}
	for n, b := range before {
		if !may[n] && after[n] != b {
			t.Errorf("%s changed", n)
		}
	}
	ct := after["/[Content_Types].xml"]
	for _, n := range []string{"/ppt/slides/slide5.xml", "/ppt/slides/slide6.xml", "/ppt/notesSlides/notesSlide2.xml", "/ppt/comments/comment2.xml", "/ppt/tags/tag2.xml", "/ppt/charts/chart2.xml"} {
		if !strings.Contains(ct, `<Override PartName="`+n+`"`) {
			t.Errorf("content types lack %s", n)
		}
	}
	// The copies, and slide3 and slide4, which the first moved down (ruling A4).
	want := []string{`{"index":3,"slide":"slide5","part":"/ppt/slides/slide5.xml","title":"","objects":3}`,
		`{"index":4,"slide":"slide3","part":"/ppt/slides/slide3.xml","title":"","objects":1}`,
		`{"index":5,"slide":"slide4","part":"/ppt/slides/slide4.xml","title":"","objects":2}`,
		`{"index":6,"slide":"slide6","part":"/ppt/slides/slide6.xml","title":"","objects":2}`}
	var got []string
	for _, c := range res.Changed {
		got = append(got, string(c))
	}
	if !slices.Equal(got, want) || len(res.Deleted) != 0 || len(res.Hazards) != 0 {
		t.Errorf("changed %s, deleted %v, hazards %v", res.Changed, res.Deleted, res.Hazards)
	}
	// The ids form.
	_, _, res, err = runChart(t, `{"ops":[{"op":"slide.duplicate","at":"slide2"}]}`, nil, Options{ChangedIDs: true})
	if err != nil || len(res.Changed) != 3 || string(res.Changed[0]) != `"slide5"` || string(res.Changed[1]) != `"slide3"` || string(res.Changed[2]) != `"slide4"` {
		t.Errorf("ids: %v %s", err, res.Changed)
	}
}

// TestSlideDuplicatePlace: with to and position the copy goes beside to,
// in to's section; at may be to.
func TestSlideDuplicatePlace(t *testing.T) {
	for _, c := range []struct{ plan, order, sections string }{
		{`{"ops":[{"op":"slide.duplicate","at":"slide4","to":"slide1","position":"before"}]}`, "slide5 slide1 slide2 slide3 slide4", "Intro: 260 256 257; Body: 258; End: 259"},
		{`{"ops":[{"op":"slide.duplicate","at":"slide1","to":"slide3","position":"after"}]}`, "slide1 slide2 slide3 slide5 slide4", "Intro: 256 257; Body: 258 260; End: 259"},
		{`{"ops":[{"op":"slide.duplicate","at":"slide2","to":"slide2","position":"before"}]}`, "slide1 slide5 slide2 slide3 slide4", "Intro: 256 260 257; Body: 258; End: 259"},
	} {
		path, _, _, err := runChart(t, c.plan, nil, Options{})
		if err != nil {
			t.Fatalf("%s: %v", c.plan, err)
		}
		if got := slideOrder(t, path); got != c.order {
			t.Errorf("%s: slides %s", c.plan, got)
		}
		if got := sections(deckParts(t, path)["/ppt/presentation.xml"]); got != c.sections {
			t.Errorf("%s: sections %s", c.plan, got)
		}
	}
	// Without sections, only the slide list changes.
	pres := deckParts(t, testdeck.SlidesChart(t))["/ppt/presentation.xml"]
	plain := regexp.MustCompile(`<p:extLst>.*</p:extLst>`).ReplaceAllString(pres, "")
	path, _, _, err := runChart(t, `{"ops":[{"op":"slide.duplicate","at":"slide3"}]}`, map[string][]byte{"ppt/presentation.xml": []byte(plain)}, Options{})
	if err != nil {
		t.Fatal(err)
	}
	if got := slideOrder(t, path); got != "slide1 slide2 slide3 slide5 slide4" {
		t.Errorf("no sections: slides %s", got)
	}
}

// TestSlideDuplicateLinks: a link on the copy keeps its target, the
// source slide included; links to the source from other slides stay.
func TestSlideDuplicateLinks(t *testing.T) {
	// slide3's action jumps to slide4: the copy's does too, and copying
	// slide4 leaves slide3's link on slide4.
	path, before, _, err := runChart(t, `{"ops":[{"op":"slide.duplicate","at":"slide3"},{"op":"slide.duplicate","at":"slide4"}]}`, nil, Options{})
	if err != nil {
		t.Fatal(err)
	}
	after := deckParts(t, path)
	if after["/ppt/slides/_rels/slide5.xml.rels"] != before["/ppt/slides/_rels/slide3.xml.rels"] || after["/ppt/slides/_rels/slide3.xml.rels"] != before["/ppt/slides/_rels/slide3.xml.rels"] {
		t.Errorf("slide3 copy relationships: %s", after["/ppt/slides/_rels/slide5.xml.rels"])
	}
	// A slide whose action jumps to itself: the copy's still jumps to
	// the source.
	self := strings.Replace(deckParts(t, testdeck.SlidesChart(t))["/ppt/slides/_rels/slide3.xml.rels"], `Target="slide4.xml"`, `Target="slide3.xml"`, 1)
	path, _, _, err = runChart(t, `{"ops":[{"op":"slide.duplicate","at":"slide3"}]}`, map[string][]byte{"ppt/slides/_rels/slide3.xml.rels": []byte(self)}, Options{})
	if err != nil {
		t.Fatal(err)
	}
	if got := deckParts(t, path)["/ppt/slides/_rels/slide5.xml.rels"]; got != self {
		t.Errorf("self link: %s", got)
	}
}

// TestSlideDuplicateLaterOps: a later op reaches the copy as slideN and
// changes it alone; changed lists the copy once, as a slide. A copy a
// later op deletes leaves the result, and a deleted slide's name is not
// given to a copy.
func TestSlideDuplicateLaterOps(t *testing.T) {
	path, before, res, err := runChart(t, `{"ops":[{"op":"slide.duplicate","at":"slide2"},{"op":"object.set","at":"slide5/s2","name":"Copy"},{"op":"object.duplicate","at":"slide5/s2","as":"d"},{"op":"slide.reorder","at":"slide5","to":"slide1","position":"before"}]}`, nil, Options{})
	if err != nil {
		t.Fatal(err)
	}
	after := deckParts(t, path)
	if after["/ppt/slides/slide2.xml"] != before["/ppt/slides/slide2.xml"] || !strings.Contains(after["/ppt/slides/slide5.xml"], `name="Copy"`) {
		t.Error("the later ops did not change the copy alone")
	}
	if got := slideOrder(t, path); got != "slide5 slide1 slide2 slide3 slide4" {
		t.Errorf("slides %s", got)
	}
	// The copy once, then every slide of the input, each moved down one
	// (ruling A4: every slide whose index changed).
	if len(res.Changed) != 5 || string(res.Changed[0]) != `{"index":1,"slide":"slide5","part":"/ppt/slides/slide5.xml","title":"","objects":4}` ||
		!strings.Contains(string(res.Changed[1]), `"index":2,"slide":"slide1"`) || !strings.Contains(string(res.Changed[2]), `"index":3,"slide":"slide2"`) ||
		!strings.Contains(string(res.Changed[3]), `"index":4,"slide":"slide3"`) || !strings.Contains(string(res.Changed[4]), `"index":5,"slide":"slide4"`) || res.Aliases["d"] != "slide5/s5" {
		t.Errorf("changed %s, aliases %v", res.Changed, res.Aliases)
	}
	// Duplicated, then deleted: nothing to report.
	_, _, res, err = runChart(t, `{"ops":[{"op":"slide.duplicate","at":"slide2"},{"op":"slide.delete","at":"slide5"}]}`, nil, Options{})
	if err != nil || len(res.Changed) != 0 || len(res.Deleted) != 0 {
		t.Errorf("duplicate and delete: %v, changed %s, deleted %v", err, res.Changed, res.Deleted)
	}
	// slide4, the highest, deleted: the copy is slide5, and slide4 stays
	// not_found.
	path, _, _, err = runChart(t, `{"ops":[{"op":"object.delete","at":"slide3/s2"},{"op":"slide.delete","at":"slide4"},{"op":"slide.duplicate","at":"slide1"}]}`, nil, Options{})
	if err != nil || slideOrder(t, path) != "slide1 slide5 slide2 slide3" {
		t.Errorf("after a delete: %v, %s", err, slideOrder(t, path))
	}
	_, _, _, err = runChart(t, `{"ops":[{"op":"object.delete","at":"slide3/s2"},{"op":"slide.delete","at":"slide4"},{"op":"slide.duplicate","at":"slide1"},{"op":"object.set","at":"slide4/s2","name":"x"}]}`, nil, Options{})
	var e *cli.Error
	if !errors.As(err, &e) || e.Code != cli.CodeNotFound || e.Path != "ops[3].at" {
		t.Errorf("deleted slide after a copy: %v", err)
	}
}

// TestSlideDuplicateDeterministic: with a fixed id source the same plan
// writes the same bytes.
func TestSlideDuplicateDeterministic(t *testing.T) {
	src := testdeck.SlidesChart(t)
	var outs []string
	for range 2 {
		out := t.TempDir() + "/out.pptx"
		if _, err := Run(src, []byte(`{"ops":[{"op":"slide.duplicate","at":"slide4"}]}`), Options{Out: out, IDs: ids.Fixed(1, time.Unix(0, 0))}); err != nil {
			t.Fatal(err)
		}
		b, err := os.ReadFile(out)
		if err != nil {
			t.Fatal(err)
		}
		outs = append(outs, string(b))
	}
	if outs[0] != outs[1] {
		t.Error("two runs differ")
	}
}

// TestSlideDuplicateRefusals: modern comments, a comment author the
// comment authors lack, no slide id left, unknown slides, the plan-level
// faults (as, position without to, to without position), unreadable
// relationships and a section listing to twice.
func TestSlideDuplicateRefusals(t *testing.T) {
	base := deckParts(t, testdeck.SlidesChart(t))
	part := func(n string) string { return base["/"+n] }
	for _, c := range []struct {
		name, plan, code, path, detail string
		over                           map[string][]byte
	}{
		{name: "modern comments", plan: `{"ops":[{"op":"slide.duplicate","at":"slide2"}]}`, code: cli.CodeOperationFailed, path: "ops[0].at", detail: "modern comments",
			over: map[string][]byte{"[Content_Types].xml": []byte(strings.Replace(part("[Content_Types].xml"), "presentationml.comments+xml", "x-modern-comments+xml", 1))}},
		{name: "author", plan: `{"ops":[{"op":"slide.duplicate","at":"slide2"}]}`, code: cli.CodeOperationFailed, path: "ops[0].at", detail: `author "0"`,
			over: map[string][]byte{"ppt/commentAuthors.xml": []byte(strings.Replace(part("ppt/commentAuthors.xml"), `id="0"`, `id="7"`, 1))}},
		{name: "no authors part", plan: `{"ops":[{"op":"slide.duplicate","at":"slide2"}]}`, code: cli.CodeOperationFailed, path: "ops[0].at", detail: "no comment authors",
			over: map[string][]byte{"ppt/_rels/presentation.xml.rels": []byte(regexp.MustCompile(`<Relationship Id="rId7"[^>]*/>`).ReplaceAllString(part("ppt/_rels/presentation.xml.rels"), ""))}},
		{name: "ids", plan: `{"ops":[{"op":"slide.duplicate","at":"slide1"}]}`, code: cli.CodeOperationFailed, path: "ops[0].at", detail: "no slide id",
			over: map[string][]byte{"ppt/presentation.xml": []byte(strings.ReplaceAll(part("ppt/presentation.xml"), `id="259"`, `id="2147483647"`))}},
		{name: "unknown", plan: `{"ops":[{"op":"slide.duplicate","at":"slide9"}]}`, code: cli.CodeNotFound, path: "ops[0].at"},
		{name: "unknown to", plan: `{"ops":[{"op":"slide.duplicate","at":"slide1","to":"slide9","position":"after"}]}`, code: cli.CodeNotFound, path: "ops[0].to"},
		{name: "as", plan: `{"ops":[{"op":"slide.duplicate","at":"slide1","as":"x y"}]}`, code: cli.CodeInvalidOperation, path: "ops[0].as"},
		{name: "position alone", plan: `{"ops":[{"op":"slide.duplicate","at":"slide1","position":"after"}]}`, code: cli.CodeInvalidOperation, path: "ops[0].position"},
		{name: "to alone", plan: `{"ops":[{"op":"slide.duplicate","at":"slide1","to":"slide2"}]}`, code: cli.CodeInvalidOperation, path: "ops[0].position"},
		{name: "object", plan: `{"ops":[{"op":"slide.duplicate","at":"slide1/s2"}]}`, code: cli.CodeInvalidOperation, path: "ops[0].at"},
		{name: "unreadable", plan: `{"ops":[{"op":"slide.duplicate","at":"slide2"}]}`, code: cli.CodeUnreadableTarget, path: "ops[0].at",
			over: map[string][]byte{"ppt/slides/_rels/slide2.xml.rels": []byte("<Relationships")}},
		{name: "other rels unreadable", plan: `{"ops":[{"op":"slide.duplicate","at":"slide2"}]}`, code: cli.CodeOperationFailed, path: "ops[0].at", detail: "cannot be read",
			over: map[string][]byte{"ppt/slides/_rels/slide3.xml.rels": []byte("<Relationships")}},
		{name: "twice", plan: `{"ops":[{"op":"slide.duplicate","at":"slide4","to":"slide1","position":"before"}]}`, code: cli.CodeOperationFailed, path: "ops[0].to", detail: "2 times",
			over: map[string][]byte{"ppt/presentation.xml": []byte(strings.Replace(part("ppt/presentation.xml"), `<p14:sldId id="258"/>`, `<p14:sldId id="258"/><p14:sldId id="256"/>`, 1))}},
	} {
		path := testdeck.SlidesChart(t)
		if c.over != nil {
			path = chartWith(t, c.over)
		}
		before, _ := os.ReadFile(path)
		_, err := Run(path, []byte(c.plan), Options{})
		var e *cli.Error
		if !errors.As(err, &e) {
			var es cli.Errors
			if errors.As(err, &es) && len(es) > 0 {
				e = es[0]
			}
		}
		if e == nil || e.Code != c.code || e.Path != c.path || !strings.Contains(e.Message+e.Detail, c.detail) {
			t.Errorf("%s: %v (%+v)", c.name, err, e)
		}
		if after, _ := os.ReadFile(path); string(after) != string(before) {
			t.Errorf("%s: the deck changed", c.name)
		}
	}
}
