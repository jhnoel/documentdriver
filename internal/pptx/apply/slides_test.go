package apply

import (
	"encoding/json"
	"errors"
	"os"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// The slide operations, end to end through Run: what slide.delete and
// slide.reorder write, keep and report, and each refusal.

// deckParts returns the deck's part bytes by name.
func deckParts(t *testing.T, path string) map[string]string {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	out := map[string]string{}
	for _, n := range p.Names() {
		pt, err := p.Part(n)
		if err != nil {
			t.Fatal(err)
		}
		b, err := pt.Bytes()
		if err != nil {
			t.Fatal(err)
		}
		out[n] = string(b)
	}
	return out
}

// slideOrder returns the deck's slide addresses in presentation order.
func slideOrder(t *testing.T, path string) string {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		t.Fatal(err)
	}
	var out []string
	for _, s := range d.Slides {
		out = append(out, model.ShortName(s))
	}
	return strings.Join(out, " ")
}

// sections returns the presentation's sections as "Name: id id; ...".
func sections(pres string) string {
	var out []string
	for _, m := range regexp.MustCompile(`<p14:section name="([^"]*)"[^>]*>(.*?)</p14:section>`).FindAllStringSubmatch(pres, -1) {
		var ids []string
		for _, id := range regexp.MustCompile(`<p14:sldId id="(\d+)"/>`).FindAllStringSubmatch(m[2], -1) {
			ids = append(ids, id[1])
		}
		out = append(out, m[1]+": "+strings.Join(ids, " "))
	}
	return strings.Join(out, "; ")
}

// runSlides applies plan to a fresh slides fixture and returns the deck,
// its parts before, the result and the error.
func runSlides(t *testing.T, plan string, opt Options) (string, map[string]string, *Result, error) {
	t.Helper()
	path := testdeck.Slides(t)
	before := deckParts(t, path)
	res, err := Run(path, []byte(plan), opt)
	return path, before, res, err
}

// TestSlideDelete: slide2 goes with its notes slide, comments, tags and
// the picture only it uses; the slide list, custom show and section
// lose it; the shared picture, notes master, its theme, comment authors
// and every other part stay byte for byte.
func TestSlideDelete(t *testing.T) {
	path, before, res, err := runSlides(t, `{"ops":[{"op":"slide.delete","at":"slide2"}]}`, Options{})
	if err != nil {
		t.Fatal(err)
	}
	after := deckParts(t, path)
	if got := slideOrder(t, path); got != "slide1 slide3 slide4" {
		t.Errorf("slides %s", got)
	}
	gone := []string{"/ppt/slides/slide2.xml", "/ppt/slides/_rels/slide2.xml.rels", "/ppt/notesSlides/notesSlide1.xml",
		"/ppt/notesSlides/_rels/notesSlide1.xml.rels", "/ppt/comments/comment1.xml", "/ppt/tags/tag1.xml", "/ppt/media/image2.png"}
	for _, n := range gone {
		if _, ok := after[n]; ok {
			t.Errorf("%s survived", n)
		}
	}
	changed := map[string]bool{"/ppt/presentation.xml": true, "/ppt/_rels/presentation.xml.rels": true, "/[Content_Types].xml": true}
	for n, b := range before {
		if changed[n] || strings.Contains(strings.Join(gone, " "), n) {
			continue
		}
		if after[n] != b {
			t.Errorf("%s changed", n)
		}
	}
	pres := after["/ppt/presentation.xml"]
	for _, want := range []string{`<p:sldIdLst><p:sldId id="256" r:id="rId2"/><p:sldId id="258" r:id="rId5"/><p:sldId id="259" r:id="rId6"/></p:sldIdLst>`,
		`<p:sldLst><p:sld r:id="rId2"/></p:sldLst>`} {
		if !strings.Contains(pres, want) {
			t.Errorf("presentation lacks %s:\n%s", want, pres)
		}
	}
	if got := sections(pres); got != "Intro: 256; Body: 258; End: 259" {
		t.Errorf("sections %s", got)
	}
	if strings.Contains(after["/ppt/_rels/presentation.xml.rels"], "slide2.xml") {
		t.Error("the presentation's relationship to slide2 survived")
	}
	ct := after["/[Content_Types].xml"]
	for _, n := range []string{"slide2.xml", "notesSlide1.xml", "comment1.xml", "tag1.xml"} {
		if strings.Contains(ct, n) {
			t.Errorf("content types still name %s", n)
		}
	}
	// changed: slide3 and slide4, whose index moved up one (ruling A4).
	if len(res.Deleted) != 1 || res.Deleted[0] != "slide2" || len(res.Changed) != 2 || !strings.Contains(string(res.Changed[0]), `"index":2,"slide":"slide3"`) ||
		!strings.Contains(string(res.Changed[1]), `"index":3,"slide":"slide4"`) || res.Saved != path {
		t.Errorf("deleted %v, changed %d, saved %q", res.Deleted, len(res.Changed), res.Saved)
	}
	if !strings.Contains(strings.Join(res.Parts, " "), "/ppt/media/image2.png") {
		t.Errorf("parts %v", res.Parts)
	}
	// Once the shape whose action jumps to slide4 is deleted, its
	// relationship is unused and goes with slide4; slide3 keeps its
	// layout relationship.
	path, _, res, err = runSlides(t, `{"ops":[{"op":"object.delete","at":"slide3/s2"},{"op":"slide.delete","at":"slide4"}]}`, Options{})
	if err != nil {
		t.Fatal(err)
	}
	after = deckParts(t, path)
	if r := after["/ppt/slides/_rels/slide3.xml.rels"]; strings.Contains(r, "slide4") || !strings.Contains(r, "slideLayout1.xml") {
		t.Errorf("slide3's relationships: %s", r)
	}
	if strings.Join(res.Deleted, " ") != "slide3/s2 slide4" {
		t.Errorf("deleted %v", res.Deleted)
	}
	// Every section keeps its place when its only slide goes.
	path, _, _, err = runSlides(t, `{"ops":[{"op":"slide.delete","at":"slide3"}]}`, Options{})
	if err != nil {
		t.Fatal(err)
	}
	if got := sections(deckParts(t, path)["/ppt/presentation.xml"]); got != "Intro: 256 257; Body: ; End: 259" {
		t.Errorf("sections %s", got)
	}
}

// TestSlideDeleteFolded: a slide folded in outline view is deleted, and
// its entry in the view properties part goes with the relationship; the
// other folded slides and the rest of the part stay byte for byte, and the
// list left empty stays. A slide something else in the part names is
// still refused.
func TestSlideDeleteFolded(t *testing.T) {
	const view, rels = "/ppt/viewProps.xml", "/ppt/_rels/viewProps.xml.rels"
	path := testdeck.SlidesFolded(t)
	before := deckParts(t, path)
	res, err := Run(path, []byte(`{"ops":[{"op":"slide.delete","at":"slide2"}]}`), Options{})
	if err != nil {
		t.Fatal(err)
	}
	after := deckParts(t, path)
	if got := slideOrder(t, path); got != "slide1 slide3 slide4" {
		t.Errorf("slides %s", got)
	}
	if want := strings.Replace(before[view], `<p:sld r:id="rId2" collapse="1"/>`, "", 1); after[view] != want || want == before[view] {
		t.Errorf("view properties %s", after[view])
	}
	if r := after[rels]; strings.Contains(r, "slide2.xml") || !strings.Contains(r, "slide1.xml") || !strings.Contains(r, "slide3.xml") {
		t.Errorf("the view properties' relationships %s", r)
	}
	if p := strings.Join(res.Parts, " "); !strings.Contains(p, view) || !strings.Contains(p, rels) {
		t.Errorf("parts %s", p)
	}
	path = testdeck.SlidesFolded(t)
	if _, err := Run(path, []byte(`{"ops":[{"op":"slide.delete","at":"slide3"},{"op":"slide.delete","at":"slide1"},{"op":"slide.delete","at":"slide2"}]}`), Options{}); err != nil {
		t.Fatal(err)
	}
	if v := deckParts(t, path)[view]; !strings.Contains(v, `</p:cViewPr><p:sldLst></p:sldLst></p:outlineViewPr>`) && !strings.Contains(v, `</p:cViewPr><p:sldLst/></p:outlineViewPr>`) {
		t.Errorf("view properties %s", v)
	}

	path = testdeck.SlidesFolded(t)
	parts := map[string][]byte{}
	for n, b := range deckParts(t, path) {
		parts[strings.TrimPrefix(n, "/")] = []byte(b)
	}
	parts["ppt/viewProps.xml"] = []byte(strings.Replace(before[view], `</p:outlineViewPr>`, `<p:extLst><p:ext uri="{X}"><p:sld r:id="rId2"/></p:ext></p:extLst></p:outlineViewPr>`, 1))
	path = testdeck.MinimalWith(t, parts)
	_, err = Run(path, []byte(`{"ops":[{"op":"slide.delete","at":"slide2"}]}`), Options{})
	var e *cli.Error
	if !errors.As(err, &e) || e.Code != cli.CodeOperationFailed || e.Path != "ops[0].at" || !strings.Contains(e.Message, "/ppt/viewProps.xml (relationship rId2)") {
		t.Errorf("a slide named elsewhere: %v", err)
	}
}

// TestSlideDeleteLaterOps: after a delete, an op that names the slide,
// or an alias made on it, is not_found; ops on other slides apply, and
// what an earlier op changed on the deleted slide leaves changed and
// aliases.
func TestSlideDeleteLaterOps(t *testing.T) {
	for _, c := range []struct{ plan, path, says string }{
		{`{"ops":[{"op":"slide.delete","at":"slide2"},{"op":"object.move","at":"slide2/s2","dx":1}]}`, "ops[1].at", ""},
		{`{"ops":[{"op":"slide.delete","at":"slide2"},{"op":"slide.delete","at":"slide2"}]}`, "ops[1].at", ""},
		{`{"ops":[{"op":"slide.delete","at":"slide2"},{"op":"slide.reorder","at":"slide1","to":"slide2","position":"after"}]}`, "ops[1].to", ""},
		{`{"ops":[{"op":"object.duplicate","at":"slide2/s2","as":"c"},{"op":"slide.delete","at":"slide2"},{"op":"object.move","at":"$c","dx":1}]}`, "ops[2].at", `no slide "slide2"`},
	} {
		path, before, _, err := runSlides(t, c.plan, Options{})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeNotFound || e.Path != c.path || !strings.Contains(e.Message+e.Detail, c.says) {
			t.Errorf("%s: %v (%+v)", c.plan, err, e)
		}
		if after := deckParts(t, path); len(after) != len(before) {
			t.Errorf("%s: the deck changed", c.plan)
		}
	}
	path, _, res, err := runSlides(t, `{"ops":[{"op":"object.duplicate","at":"slide2/s2","as":"c"},{"op":"object.move","at":"slide1/s2","dx":1},{"op":"slide.delete","at":"slide2"},{"op":"object.move","at":"slide3/s2","dx":1}]}`, Options{})
	if err != nil {
		t.Fatal(err)
	}
	var ids []string
	for _, c := range res.Changed {
		ids = append(ids, regexp.MustCompile(`"(?:id|slide)":"([^"]*)"`).FindStringSubmatch(string(c))[1])
	}
	// slide3 and slide4 moved up one (ruling A4).
	if strings.Join(ids, " ") != "slide1/s2 slide3/s2 slide3 slide4" || len(res.Aliases) != 0 || strings.Join(res.Deleted, " ") != "slide2" {
		t.Errorf("changed %v, aliases %v, deleted %v", ids, res.Aliases, res.Deleted)
	}
	if got := slideOrder(t, path); got != "slide1 slide3 slide4" {
		t.Errorf("slides %s", got)
	}
}

// TestSlideDeleteRefusals: the only slide, a slide another slide links
// to, a slide the presentation names from something else, and a slide
// whose relationships cannot be read.
func TestSlideDeleteRefusals(t *testing.T) {
	for _, c := range []struct {
		name, plan, code, path, detail string
		over                           map[string][]byte
	}{
		{name: "linked", plan: `{"ops":[{"op":"slide.delete","at":"slide4"}]}`, code: cli.CodeOperationFailed, path: "ops[0].at", detail: "slide3 (relationship rId2)"},
		{name: "last", plan: `{"ops":[{"op":"slide.delete","at":"slide1"},{"op":"slide.delete","at":"slide2"},{"op":"slide.delete","at":"slide3"},{"op":"slide.delete","at":"slide4"}]}`,
			code: cli.CodeOperationFailed, path: "ops[3].at", detail: "only slide"},
		{name: "unknown", plan: `{"ops":[{"op":"slide.delete","at":"slide9"}]}`, code: cli.CodeNotFound, path: "ops[0].at"},
		// A presentation element other than the slide list and custom
		// shows that names the slide's relationship.
		{name: "named elsewhere", plan: `{"ops":[{"op":"slide.delete","at":"slide2"}]}`, code: cli.CodeOperationFailed, path: "ops[0].at", detail: "p:tags",
			over: map[string][]byte{"ppt/presentation.xml": []byte(strings.Replace(slidesPart(t, "ppt/presentation.xml"), `<p:extLst>`, `<p:custDataLst><p:tags r:id="rId4"/></p:custDataLst><p:extLst>`, 1))}},
		{name: "unreadable", plan: `{"ops":[{"op":"slide.delete","at":"slide2"}]}`, code: cli.CodeUnreadableTarget, path: "ops[0].at",
			over: map[string][]byte{"ppt/slides/_rels/slide2.xml.rels": []byte("<Relationships")}},
	} {
		path := testdeck.Slides(t)
		if c.over != nil {
			path = slidesWith(t, c.over)
		}
		before, _ := os.ReadFile(path)
		_, err := Run(path, []byte(c.plan), Options{})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != c.code || e.Path != c.path || !strings.Contains(e.Message+e.Detail, c.detail) {
			t.Errorf("%s: %v (%+v)", c.name, err, e)
		}
		if after, _ := os.ReadFile(path); string(after) != string(before) {
			t.Errorf("%s: the deck changed", c.name)
		}
	}
}

// slidesPart returns a part of the slides fixture overlay as text.
func slidesPart(t *testing.T, name string) string {
	t.Helper()
	b, err := os.ReadFile(testdeck.Root() + "/testdata/decks/slides/" + name)
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// slidesWith is the slides fixture with the zip members over replaced,
// as testdeck.MinimalWith does for the minimal deck.
func slidesWith(t *testing.T, over map[string][]byte) string {
	t.Helper()
	src := deckParts(t, testdeck.Slides(t))
	all := map[string][]byte{}
	for n, b := range src {
		all[strings.TrimPrefix(n, "/")] = []byte(b)
	}
	for n, b := range over {
		all[n] = b
	}
	return testdeck.MinimalWith(t, all)
}

// TestSlideReorder: the slide list, the sections (the slide joins the
// target's section; one left empty stays), the custom show untouched,
// changed listing the moved slide as read lists it, and a move to where
// the slide already is writing nothing.
func TestSlideReorder(t *testing.T) {
	for _, c := range []struct {
		plan, order, sections, changed, ids string
	}{
		{`{"ops":[{"op":"slide.reorder","at":"slide4","to":"slide1","position":"before"}]}`, "slide4 slide1 slide2 slide3", "Intro: 259 256 257; Body: 258; End: ",
			`{"index":1,"slide":"slide4","part":"/ppt/slides/slide4.xml","title":"","objects":1}`, "slide4 slide1 slide2 slide3"},
		{`{"ops":[{"op":"slide.reorder","at":"slide1","to":"slide3","position":"after"}]}`, "slide2 slide3 slide1 slide4", "Intro: 257; Body: 258 256; End: 259",
			`{"index":3,"slide":"slide1","part":"/ppt/slides/slide1.xml","title":"","objects":4}`, "slide2 slide3 slide1"},
		{`{"ops":[{"op":"slide.reorder","at":"slide3","to":"slide2","position":"before"},{"op":"slide.reorder","at":"slide3","to":"slide1","position":"before"}]}`, "slide3 slide1 slide2 slide4", "Intro: 258 256 257; Body: ; End: 259",
			`{"index":1,"slide":"slide3","part":"/ppt/slides/slide3.xml","title":"","objects":1}`, "slide3 slide1 slide2"},
	} {
		path, before, res, err := runSlides(t, c.plan, Options{})
		if err != nil {
			t.Fatalf("%s: %v", c.plan, err)
		}
		after := deckParts(t, path)
		if got := slideOrder(t, path); got != c.order {
			t.Errorf("%s: slides %s", c.plan, got)
		}
		if got := sections(after["/ppt/presentation.xml"]); got != c.sections {
			t.Errorf("%s: sections %s", c.plan, got)
		}
		if !strings.Contains(after["/ppt/presentation.xml"], `<p:sldLst><p:sld r:id="rId4"/><p:sld r:id="rId2"/></p:sldLst>`) {
			t.Errorf("%s: the custom show changed", c.plan)
		}
		for n, b := range before {
			if n != "/ppt/presentation.xml" && after[n] != b {
				t.Errorf("%s: %s changed", c.plan, n)
			}
		}
		// changed lists every slide whose index changed, in deck order,
		// the moved one among them as read lists it.
		var ids []string
		moved := false
		for _, ch := range res.Changed {
			var v struct{ Slide string }
			if err := json.Unmarshal(ch, &v); err != nil {
				t.Fatal(err)
			}
			ids = append(ids, v.Slide)
			moved = moved || string(ch) == c.changed
		}
		if strings.Join(ids, " ") != c.ids || !moved || len(res.Deleted) != 0 || strings.Join(res.Parts, " ") != "/ppt/presentation.xml" {
			t.Errorf("%s: changed %s, deleted %v, parts %v", c.plan, res.Changed, res.Deleted, res.Parts)
		}
	}
	// No-ops: already there (across a section boundary too: the order
	// stands, so the slide keeps its section), and there and back.
	for _, plan := range []string{
		`{"ops":[{"op":"slide.reorder","at":"slide2","to":"slide3","position":"before"}]}`,
		`{"ops":[{"op":"slide.reorder","at":"slide1","to":"slide2","position":"before"}]}`,
		`{"ops":[{"op":"slide.reorder","at":"slide2","to":"slide1","position":"after"}]}`,
		`{"ops":[{"op":"slide.reorder","at":"slide1","to":"slide2","position":"after"},{"op":"slide.reorder","at":"slide1","to":"slide2","position":"before"}]}`,
	} {
		path := testdeck.Slides(t)
		before, _ := os.ReadFile(path)
		res, err := Run(path, []byte(plan), Options{})
		if err != nil {
			t.Fatalf("%s: %v", plan, err)
		}
		after, _ := os.ReadFile(path)
		if string(after) != string(before) || res.Saved != "" || res.NewBase != res.Base || len(res.Changed) != 0 {
			t.Errorf("%s: a reorder that changes nothing wrote %q, changed %s", plan, res.Saved, res.Changed)
		}
	}
	// Ids form of changed.
	_, _, res, err := runSlides(t, `{"ops":[{"op":"slide.reorder","at":"slide4","to":"slide1","position":"before"}]}`, Options{ChangedIDs: true})
	if err != nil || len(res.Changed) != 4 || string(res.Changed[0]) != `"slide4"` || string(res.Changed[3]) != `"slide3"` {
		t.Errorf("ids: %v %s", err, res.Changed)
	}
}

// TestSlideReorderSharedID: two slides of one id, which the sections
// list once, move in the slide list; their one section entry stays.
func TestSlideReorderSharedID(t *testing.T) {
	pres := strings.NewReplacer(`<p:sldId id="259"`, `<p:sldId id="256"`, `<p14:sldId id="259"/>`, ``).Replace(slidesPart(t, "ppt/presentation.xml"))
	for _, position := range []string{"before", "after"} {
		path := slidesWith(t, map[string][]byte{"ppt/presentation.xml": []byte(pres)})
		if _, err := Run(path, []byte(`{"ops":[{"op":"slide.reorder","at":"slide4","to":"slide1","position":"`+position+`"}]}`), Options{}); err != nil {
			t.Fatalf("%s: %v", position, err)
		}
		order := map[string]string{"before": "slide4 slide1 slide2 slide3", "after": "slide1 slide4 slide2 slide3"}[position]
		if got := slideOrder(t, path); got != order {
			t.Errorf("%s: slides %s", position, got)
		}
		if got := sections(deckParts(t, path)["/ppt/presentation.xml"]); got != sections(pres) {
			t.Errorf("%s: sections %s", position, got)
		}
	}
}

// TestSlideReorderWhitespace: in a presentation part whose slide lists
// are indented (as python-pptx and others write them), a move keeps the
// whitespace between the list's entries where it was, so a plan whose
// moves end where they started writes nothing, within a section and in
// a deck without sections (hunt3 #6).
func TestSlideReorderWhitespace(t *testing.T) {
	pres := slidesPart(t, "ppt/presentation.xml")
	pretty := strings.NewReplacer("<p:sldId ", "\n    <p:sldId ", "</p:sldIdLst>", "\n  </p:sldIdLst>",
		"<p14:sldId ", "\n      <p14:sldId ", "</p14:sldIdLst>", "\n    </p14:sldIdLst>").Replace(pres)
	i, j := strings.Index(pretty, "<p:extLst>"), strings.Index(pretty, "</p:extLst>")
	flat := pretty[:i] + pretty[j+len("</p:extLst>"):]
	for _, c := range []struct{ name, pres, plan string }{
		{"no sections", flat, `{"ops":[{"op":"slide.reorder","at":"slide1","to":"slide4","position":"after"},{"op":"slide.reorder","at":"slide1","to":"slide2","position":"before"}]}`},
		{"no sections, three moves", flat, `{"ops":[{"op":"slide.reorder","at":"slide3","to":"slide1","position":"before"},{"op":"slide.reorder","at":"slide2","to":"slide4","position":"after"},{"op":"slide.reorder","at":"slide2","to":"slide1","position":"after"},{"op":"slide.reorder","at":"slide3","to":"slide2","position":"after"}]}`},
		{"within a section", pretty, `{"ops":[{"op":"slide.reorder","at":"slide1","to":"slide2","position":"after"},{"op":"slide.reorder","at":"slide1","to":"slide2","position":"before"}]}`},
	} {
		path := slidesWith(t, map[string][]byte{"ppt/presentation.xml": []byte(c.pres)})
		before, _ := os.ReadFile(path)
		res, err := Run(path, []byte(c.plan), Options{})
		if err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		after, _ := os.ReadFile(path)
		if string(after) != string(before) || len(res.Parts) != 0 || len(res.Changed) != 0 {
			t.Errorf("%s: wrote %v, changed %s", c.name, res.Parts, res.Changed)
		}
	}
	// One move: the entries trade places, the indentation stays.
	path := slidesWith(t, map[string][]byte{"ppt/presentation.xml": []byte(flat)})
	if _, err := Run(path, []byte(`{"ops":[{"op":"slide.reorder","at":"slide1","to":"slide4","position":"after"}]}`), Options{}); err != nil {
		t.Fatal(err)
	}
	want := "<p:sldIdLst>\n    <p:sldId id=\"257\" r:id=\"rId4\"/>\n    <p:sldId id=\"258\" r:id=\"rId5\"/>\n    <p:sldId id=\"259\" r:id=\"rId6\"/>\n    <p:sldId id=\"256\" r:id=\"rId2\"/>\n  </p:sldIdLst>"
	if got := deckParts(t, path)["/ppt/presentation.xml"]; !strings.Contains(got, want) {
		t.Errorf("one move:\n%s\nwant %s", got, want)
	}
}

// TestSlideReorderAddresses: slide addresses are part names, so after a
// reorder a later op's slide3/s2 is the same object, wherever slide3 now
// stands.
func TestSlideReorderAddresses(t *testing.T) {
	_, _, res, err := runSlides(t, `{"ops":[{"op":"slide.reorder","at":"slide3","to":"slide1","position":"before"},{"op":"object.set","at":"slide3/s2","name":"Moved"}]}`, Options{})
	if err != nil {
		t.Fatal(err)
	}
	if len(res.Changed) != 4 || !strings.Contains(string(res.Changed[0]), `"id":"slide3/s2","kind":"shape","name":"Moved"`) || !strings.Contains(string(res.Changed[1]), `"index":1,"slide":"slide3"`) ||
		!strings.Contains(string(res.Changed[3]), `"index":3,"slide":"slide2"`) {
		t.Errorf("changed %s", res.Changed)
	}
}

// TestSlideReorderRefusals: at and to the same slide, a missing slide,
// a slide the sections do not list, and the plan-level faults.
func TestSlideReorderRefusals(t *testing.T) {
	pres := slidesPart(t, "ppt/presentation.xml")
	for _, c := range []struct {
		name, plan, code, path string
		over                   map[string][]byte
	}{
		{name: "itself", plan: `{"ops":[{"op":"slide.reorder","at":"slide2","to":"slide2.xml","position":"before"}]}`, code: cli.CodeOperationFailed, path: "ops[0].to"},
		{name: "no at", plan: `{"ops":[{"op":"slide.reorder","at":"slide9","to":"slide2","position":"before"}]}`, code: cli.CodeNotFound, path: "ops[0].at"},
		{name: "no to", plan: `{"ops":[{"op":"slide.reorder","at":"slide2","to":"slide9","position":"before"}]}`, code: cli.CodeNotFound, path: "ops[0].to"},
		{name: "unsectioned", plan: `{"ops":[{"op":"slide.reorder","at":"slide4","to":"slide1","position":"before"}]}`, code: cli.CodeOperationFailed, path: "ops[0].at",
			over: map[string][]byte{"ppt/presentation.xml": []byte(strings.Replace(pres, `<p14:sldId id="259"/>`, ``, 1))}},
		{name: "twice", plan: `{"ops":[{"op":"slide.reorder","at":"slide4","to":"slide1","position":"before"}]}`, code: cli.CodeOperationFailed, path: "ops[0].to",
			over: map[string][]byte{"ppt/presentation.xml": []byte(strings.Replace(pres, `<p14:sldId id="258"/>`, `<p14:sldId id="258"/><p14:sldId id="256"/>`, 1))}},
		{name: "position", plan: `{"ops":[{"op":"slide.reorder","at":"slide4","to":"slide1"}]}`, code: cli.CodeInvalidOperation, path: "ops[0].position"},
		{name: "object", plan: `{"ops":[{"op":"slide.reorder","at":"slide4/s2","to":"slide1","position":"after"}]}`, code: cli.CodeInvalidOperation, path: "ops[0].at"},
		{name: "alias", plan: `{"ops":[{"op":"slide.delete","at":"$x"}]}`, code: cli.CodeInvalidOperation, path: "ops[0].at"},
	} {
		path := testdeck.Slides(t)
		if c.over != nil {
			path = slidesWith(t, c.over)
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
		if e == nil || e.Code != c.code || e.Path != c.path {
			t.Errorf("%s: %v (%+v)", c.name, err, e)
		}
		if after, _ := os.ReadFile(path); string(after) != string(before) {
			t.Errorf("%s: the deck changed", c.name)
		}
	}
}
