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
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// slide.add end to end through Run, on the four-slide fixture with two
// more layouts (testdeck.SlidesLayouts): the slide part it writes, where
// the slide goes, what changed reports, later operations on the new
// slide and each refusal.

// layoutsWith is the layouts fixture with the zip members over
// replaced.
func layoutsWith(t *testing.T, over map[string][]byte) string {
	t.Helper()
	all := map[string][]byte{}
	for n, b := range deckParts(t, testdeck.SlidesLayouts(t)) {
		all[strings.TrimPrefix(n, "/")] = []byte(b)
	}
	for n, b := range over {
		all[n] = b
	}
	return testdeck.MinimalWith(t, all)
}

// runLayouts applies plan to a fresh layouts fixture (with over applied,
// if any) and returns the deck, its parts before, the result and the
// error.
func runLayouts(t *testing.T, plan string, over map[string][]byte, opt Options) (string, map[string]string, *Result, error) {
	t.Helper()
	path := testdeck.SlidesLayouts(t)
	if over != nil {
		path = layoutsWith(t, over)
	}
	before := deckParts(t, path)
	res, err := Run(path, []byte(plan), opt)
	return path, before, res, err
}

// blankIDs replaces creation id values with *.
func blankIDs(s string) string {
	return regexp.MustCompile(`(creationId [^>]*?(?:id|val)=")[^"]*`).ReplaceAllString(s, "${1}*")
}

// The slides slide.add writes from the fixture's layouts, creation ids
// blanked: the form of apache-poi's 60042.pptx slide2 (PowerPoint 14,
// "Title and Content") with the a16:creationId of tika's
// testPPT_oleWorkbook.pptx (PowerPoint 16). slideLayout2's date, footer
// and slide number placeholders, its marker shape and its content
// placeholder's hasCustomPrompt are left out; slideLayout3's picture
// placeholder has no text body and its body keeps orient and sz.
const (
	newSlideHead = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n" +
		`<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">` +
		`<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>`
	newSlideTail = `</p:spTree><p:extLst><p:ext uri="{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}"><p14:creationId xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" val="*"/></p:ext></p:extLst></p:cSld>` +
		`<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>`
	newSlideNV    = `<a:extLst><a:ext uri="{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}"><a16:creationId xmlns:a16="http://schemas.microsoft.com/office/drawing/2014/main" id="*"/></a:ext></a:extLst></p:cNvPr><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr>`
	newSlideText  = `<p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody></p:sp>`
	titleAndBody  = newSlideHead + `<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title 1">` + newSlideNV + `<p:ph type="title"/></p:nvPr></p:nvSpPr>` + newSlideText + `<p:sp><p:nvSpPr><p:cNvPr id="3" name="Content Placeholder 2">` + newSlideNV + `<p:ph idx="1"/></p:nvPr></p:nvSpPr>` + newSlideText + newSlideTail
	pictureLayout = newSlideHead + `<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title 1">` + newSlideNV + `<p:ph type="title"/></p:nvPr></p:nvSpPr>` + newSlideText +
		`<p:sp><p:nvSpPr><p:cNvPr id="3" name="Picture Placeholder 2">` + newSlideNV + `<p:ph type="pic" idx="1"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>` +
		`<p:sp><p:nvSpPr><p:cNvPr id="4" name="Text Placeholder 3">` + newSlideNV + `<p:ph type="body" orient="vert" sz="half" idx="2"/></p:nvPr></p:nvSpPr>` + newSlideText + newSlideTail
)

// TestSlideAdd: slideLayout2 makes slide5 at the end of the deck and of
// its last section; slideLayout3 makes slide6 before slide1, in
// slide1's section. Each slide part, its relationship to its layout and
// the presentation's relationships are as PowerPoint writes them; every
// creation id is distinct; every part of the input but the presentation,
// its relationships and the content types is unchanged, and changed
// lists each new slide as read lists it.
func TestSlideAdd(t *testing.T) {
	path, before, res, err := runLayouts(t, `{"ops":[{"op":"slide.add","layout":"slideLayout2"},{"op":"slide.add","layout":"/ppt/slideLayouts/slideLayout3.xml","to":"slide1","position":"before"}]}`, nil, Options{})
	if err != nil {
		t.Fatal(err)
	}
	after := deckParts(t, path)
	if got := slideOrder(t, path); got != "slide6 slide1 slide2 slide3 slide4 slide5" {
		t.Errorf("slides %s", got)
	}
	pres := after["/ppt/presentation.xml"]
	if !strings.Contains(pres, `<p:sldIdLst><p:sldId id="261" r:id="rId12"/><p:sldId id="256" r:id="rId2"/><p:sldId id="257" r:id="rId4"/><p:sldId id="258" r:id="rId5"/><p:sldId id="259" r:id="rId6"/><p:sldId id="260" r:id="rId11"/></p:sldIdLst>`) {
		t.Errorf("slide list:\n%s", pres)
	}
	if got := sections(pres); got != "Intro: 261 256 257; Body: 258; End: 259 260" {
		t.Errorf("sections %s", got)
	}
	if r := after["/ppt/_rels/presentation.xml.rels"]; !strings.Contains(r, `<Relationship Id="rId11" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide5.xml"/><Relationship Id="rId12" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide6.xml"/>`) {
		t.Errorf("presentation relationships: %s", r)
	}
	rels := func(layout string) string {
		return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/` + layout + `"/></Relationships>`
	}
	for n, want := range map[string]string{
		"/ppt/slides/slide5.xml":            titleAndBody,
		"/ppt/slides/slide6.xml":            pictureLayout,
		"/ppt/slides/_rels/slide5.xml.rels": rels("slideLayout2.xml"),
		"/ppt/slides/_rels/slide6.xml.rels": rels("slideLayout3.xml"),
	} {
		got := after[n]
		if strings.HasSuffix(n, ".xml") {
			got = blankIDs(got)
		}
		if got != want {
			t.Errorf("%s:\n%s\nwant\n%s", n, got, want)
		}
	}
	all := creationID.FindAllStringSubmatch(after["/ppt/slides/slide5.xml"]+after["/ppt/slides/slide6.xml"], -1)
	seen := map[string]bool{}
	for _, m := range all {
		if seen[m[1]] || m[1] == "" {
			t.Errorf("creation id %q repeats", m[1])
		}
		seen[m[1]] = true
	}
	if len(all) != 7 {
		t.Errorf("%d creation ids, want 7", len(all))
	}
	ct := after["/[Content_Types].xml"]
	for _, s := range []string{"slide5", "slide6"} {
		if !strings.Contains(ct, `<Override PartName="/ppt/slides/`+s+`.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>`) {
			t.Errorf("content types lack %s: %s", s, ct)
		}
	}
	var added []string
	for n, b := range after {
		old, ok := before[n]
		switch {
		case !ok:
			added = append(added, n)
		case b != old && n != "/ppt/presentation.xml" && n != "/ppt/_rels/presentation.xml.rels" && n != "/[Content_Types].xml":
			t.Errorf("untargeted part %s changed", n)
		}
	}
	slices.Sort(added)
	if strings.Join(added, " ") != "/ppt/slides/_rels/slide5.xml.rels /ppt/slides/_rels/slide6.xml.rels /ppt/slides/slide5.xml /ppt/slides/slide6.xml" {
		t.Errorf("new parts %v", added)
	}
	if len(before) != len(after)-len(added) {
		t.Errorf("parts went: %d before, %d after", len(before), len(after))
	}
	// The new slides, and every slide the one placed first moved down
	// (ruling A4).
	want := []string{
		`{"index":1,"slide":"slide6","part":"/ppt/slides/slide6.xml","title":"","objects":3}`,
		`{"index":2,"slide":"slide1","part":"/ppt/slides/slide1.xml","title":"","objects":4}`,
		`{"index":3,"slide":"slide2","part":"/ppt/slides/slide2.xml","title":"","objects":3}`,
		`{"index":4,"slide":"slide3","part":"/ppt/slides/slide3.xml","title":"","objects":1}`,
		`{"index":5,"slide":"slide4","part":"/ppt/slides/slide4.xml","title":"","objects":1}`,
		`{"index":6,"slide":"slide5","part":"/ppt/slides/slide5.xml","title":"","objects":2}`,
	}
	var got []string
	for _, c := range res.Changed {
		got = append(got, string(c))
	}
	if !slices.Equal(got, want) || len(res.Hazards) != 0 {
		t.Errorf("changed %s, hazards %v", res.Changed, res.Hazards)
	}
}

// TestSlideAddRead: read shows the new slide's placeholders empty, with
// the boxes they inherit (slideLayout2's from the master, slideLayout3's
// from the layout), and the deck summary lists the layouts with the
// placeholders slide.add gives a slide, in its order.
func TestSlideAddRead(t *testing.T) {
	path, _, _, err := runLayouts(t, `{"ops":[{"op":"slide.add","layout":"slideLayout2"},{"op":"slide.add","layout":"slideLayout3"}]}`, nil, Options{})
	if err != nil {
		t.Fatal(err)
	}
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		t.Fatal(err)
	}
	var got []string
	for _, s := range []string{"/ppt/slides/slide5.xml", "/ppt/slides/slide6.xml"} {
		sl, err := d.ReadSlide(s)
		if err != nil {
			t.Fatal(err)
		}
		for _, o := range sl.Objects {
			j, err := view.ObjectJSON(o, view.Options{Slide: sl.Name})
			if err != nil {
				t.Fatal(err)
			}
			got = append(got, string(j))
		}
	}
	want := []string{
		`{"id":"slide5/s2","kind":"shape","name":"Title 1","ph":{"type":"title"},"geom":"rect","box":[66,28.75,828,104.38],"html":"<p></p>"}`,
		`{"id":"slide5/s3","kind":"shape","name":"Content Placeholder 2","ph":{"idx":"1"},"geom":"rect","box":[66,143.75,828,342.63],"html":"<p></p>"}`,
		`{"id":"slide6/s2","kind":"shape","name":"Title 1","ph":{"type":"title"},"geom":"rect","box":[66.13,36,309.62,126],"html":"<p></p>"}`,
		`{"id":"slide6/s3","kind":"shape","name":"Picture Placeholder 2","ph":{"type":"pic","idx":"1"},"geom":"rect","box":[408.13,77.75,486,383.75]}`,
		`{"id":"slide6/s4","kind":"shape","name":"Text Placeholder 3","ph":{"type":"body","idx":"2"},"geom":"rect","box":[66.13,162,309.62,300.13],"html":"<p></p>"}`,
	}
	if strings.Join(got, "\n") != strings.Join(want, "\n") {
		t.Errorf("objects:\n%s\nwant\n%s", strings.Join(got, "\n"), strings.Join(want, "\n"))
	}
	lays, om := d.Layouts()
	out, err := view.SlideList(nil, lays, nil, om, "")
	if err != nil {
		t.Fatal(err)
	}
	for _, w := range []string{
		`{"layout":"slideLayout1","part":"/ppt/slideLayouts/slideLayout1.xml","name":"Blank","type":"blank","master":"/ppt/slideMasters/slideMaster1.xml","placeholders":[]}`,
		`{"layout":"slideLayout2","part":"/ppt/slideLayouts/slideLayout2.xml","name":"Title and Content","type":"obj","master":"/ppt/slideMasters/slideMaster1.xml","placeholders":[{"type":"title"},{"idx":"1"}]}`,
		`{"layout":"slideLayout3","part":"/ppt/slideLayouts/slideLayout3.xml","name":"Picture with Caption","type":"picTx","master":"/ppt/slideMasters/slideMaster1.xml","placeholders":[{"type":"title"},{"type":"pic","idx":"1"},{"type":"body","idx":"2"}]}`,
		`"notes": []`,
	} {
		if !strings.Contains(string(out), w) {
			t.Errorf("summary lacks %s:\n%s", w, out)
		}
	}
}

// TestLayoutsNotes: a layout that cannot be read is left out of the
// summary with a note at its part; the others are listed.
func TestLayoutsNotes(t *testing.T) {
	path := layoutsWith(t, map[string][]byte{"ppt/slideLayouts/slideLayout3.xml": []byte("<p:sldLayout")})
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		t.Fatal(err)
	}
	lays, om := d.Layouts()
	out, err := view.SlideList(nil, lays, nil, om, "")
	if err != nil {
		t.Fatal(err)
	}
	if len(lays) != 2 || len(om) != 1 || !strings.Contains(string(out), `{"at":"/ppt/slideLayouts/slideLayout3.xml","reason":"the part cannot be read: `) {
		t.Errorf("summary:\n%s", out)
	}
}

// TestSlideAddLaterOps: later operations reach the new slide as slideN
// and its placeholders as slideN/s2...; changed lists the slide once,
// with the title text.set gave it. A slide added and then deleted
// leaves the result; a deleted slide's name is not given to a new one.
func TestSlideAddLaterOps(t *testing.T) {
	path, _, res, err := runLayouts(t, `{"ops":[{"op":"slide.add","layout":"slideLayout2"},{"op":"text.set","at":"slide5/s2","html":"Agenda"},{"op":"object.set","at":"slide5/s3","name":"Points"},{"op":"object.add","at":"slide5","kind":"shape","name":"Box","geom":"rect","box":[10,10,50,50],"as":"b"}]}`, nil, Options{})
	if err != nil {
		t.Fatal(err)
	}
	s5 := deckParts(t, path)["/ppt/slides/slide5.xml"]
	if !strings.Contains(s5, `<a:t>Agenda</a:t>`) || !strings.Contains(s5, `name="Points"`) {
		t.Errorf("slide5: %s", s5)
	}
	if len(res.Changed) != 1 || string(res.Changed[0]) != `{"index":5,"slide":"slide5","part":"/ppt/slides/slide5.xml","title":"Agenda","objects":3}` || res.Aliases["b"] != "slide5/s4" {
		t.Errorf("changed %s, aliases %v", res.Changed, res.Aliases)
	}
	_, _, res, err = runLayouts(t, `{"ops":[{"op":"slide.add","layout":"slideLayout2"},{"op":"slide.delete","at":"slide5"}]}`, nil, Options{})
	if err != nil || len(res.Changed) != 0 || len(res.Deleted) != 0 {
		t.Errorf("add and delete: %v, changed %s, deleted %v", err, res.Changed, res.Deleted)
	}
	path, _, _, err = runLayouts(t, `{"ops":[{"op":"object.delete","at":"slide3/s2"},{"op":"slide.delete","at":"slide4"},{"op":"slide.add","layout":"slideLayout2","to":"slide1","position":"after"}]}`, nil, Options{})
	if err != nil || slideOrder(t, path) != "slide1 slide5 slide2 slide3" {
		t.Errorf("after a delete: %v, %s", err, slideOrder(t, path))
	}
}

// TestSlideAddNoSlideList: a deck with no slide list (python-pptx's
// default.pptx and 14 more corpus decks, templates or empty) gains one
// where CT_Presentation places it, after the master lists and before the
// slide size, holding the new slide; slide.duplicate in the same plan
// copies that slide into it.
func TestSlideAddNoSlideList(t *testing.T) {
	base := deckParts(t, testdeck.Minimal(t))
	pres := strings.Replace(base["/ppt/presentation.xml"], `<p:sldIdLst><p:sldId id="256" r:id="rId2"/></p:sldIdLst>`, "", 1)
	prels := regexp.MustCompile(`<Relationship Id="rId2"[^>]*/>`).ReplaceAllString(base["/ppt/_rels/presentation.xml.rels"], "")
	over := map[string][]byte{"ppt/presentation.xml": []byte(pres), "ppt/_rels/presentation.xml.rels": []byte(prels)}
	for _, plan := range []string{
		`{"ops":[{"op":"slide.add","layout":"slideLayout1"}]}`,
		`{"ops":[{"op":"slide.add","layout":"slideLayout1"},{"op":"slide.duplicate","at":"slide2"}]}`,
	} {
		empty := testdeck.MinimalWith(t, over)
		res, err := Run(empty, []byte(plan), Options{})
		if err != nil {
			t.Fatalf("%s: %v", plan, err)
		}
		got := deckParts(t, empty)["/ppt/presentation.xml"]
		entries := `<p:sldId id="256" r:id="rId\d+"/>`
		if strings.Contains(plan, "duplicate") {
			entries += `<p:sldId id="257" r:id="rId\d+"/>`
		}
		if !regexp.MustCompile(`</p:sldMasterIdLst><p:sldIdLst>` + entries + `</p:sldIdLst><p:sldSz `).MatchString(got) {
			t.Errorf("%s: presentation.xml:\n%s", plan, got)
		}
		if want := strings.Count(plan, `"op"`); len(res.Changed) != want {
			t.Errorf("%s: changed %s, want %d slides", plan, res.Changed, want)
		}
	}
}

// TestSlideAddDeterministic: with a fixed id source the same plan
// writes the same bytes.
func TestSlideAddDeterministic(t *testing.T) {
	src := testdeck.SlidesLayouts(t)
	var outs []string
	for range 2 {
		out := t.TempDir() + "/out.pptx"
		if _, err := Run(src, []byte(`{"ops":[{"op":"slide.add","layout":"slideLayout3"}]}`), Options{Out: out, IDs: ids.Fixed(1, time.Unix(0, 0))}); err != nil {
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

// TestSlideAddRefusals: an unknown layout, one no master lists, an
// unreadable layout, no slide id left, the plan-level faults, an unknown
// to and a section listing to twice. None changes the deck.
func TestSlideAddRefusals(t *testing.T) {
	base := deckParts(t, testdeck.SlidesLayouts(t))
	part := func(n string) string { return base["/"+n] }
	for _, c := range []struct {
		name, plan, code, path, detail string
		over                           map[string][]byte
	}{
		{name: "unknown", plan: `{"ops":[{"op":"slide.add","layout":"slideLayout9"}]}`, code: cli.CodeNotFound, path: "ops[0].layout"},
		{name: "a slide", plan: `{"ops":[{"op":"slide.add","layout":"slide1"}]}`, code: cli.CodeNotFound, path: "ops[0].layout"},
		{name: "not listed", plan: `{"ops":[{"op":"slide.add","layout":"slideLayout3"}]}`, code: cli.CodeNotFound, path: "ops[0].layout",
			over: map[string][]byte{"ppt/slideMasters/slideMaster1.xml": []byte(strings.Replace(part("ppt/slideMasters/slideMaster1.xml"), `<p:sldLayoutId id="2147483651" r:id="rId4"/>`, "", 1))}},
		{name: "unreadable layout", plan: `{"ops":[{"op":"slide.add","layout":"slideLayout2"}]}`, code: cli.CodeUnreadableTarget, path: "ops[0].layout",
			over: map[string][]byte{"ppt/slideLayouts/slideLayout2.xml": []byte("<p:sldLayout")}},
		{name: "ids", plan: `{"ops":[{"op":"slide.add","layout":"slideLayout2"}]}`, code: cli.CodeOperationFailed, path: "ops[0].layout", detail: "no slide id",
			over: map[string][]byte{"ppt/presentation.xml": []byte(strings.ReplaceAll(part("ppt/presentation.xml"), `id="259"`, `id="2147483647"`))}},
		{name: "empty", plan: `{"ops":[{"op":"slide.add","layout":""}]}`, code: cli.CodeInvalidOperation, path: "ops[0].layout"},
		{name: "missing", plan: `{"ops":[{"op":"slide.add"}]}`, code: cli.CodeInvalidPlan, path: "ops[0].layout"},
		{name: "unknown to", plan: `{"ops":[{"op":"slide.add","layout":"slideLayout2","to":"slide9","position":"after"}]}`, code: cli.CodeNotFound, path: "ops[0].to"},
		{name: "position alone", plan: `{"ops":[{"op":"slide.add","layout":"slideLayout2","position":"after"}]}`, code: cli.CodeInvalidOperation, path: "ops[0].position"},
		{name: "to alone", plan: `{"ops":[{"op":"slide.add","layout":"slideLayout2","to":"slide2"}]}`, code: cli.CodeInvalidOperation, path: "ops[0].position"},
		{name: "object to", plan: `{"ops":[{"op":"slide.add","layout":"slideLayout2","to":"slide1/s2","position":"after"}]}`, code: cli.CodeInvalidOperation, path: "ops[0].to"},
		{name: "as", plan: `{"ops":[{"op":"slide.add","layout":"slideLayout2","as":"x y"}]}`, code: cli.CodeInvalidOperation, path: "ops[0].as"},
		{name: "twice", plan: `{"ops":[{"op":"slide.add","layout":"slideLayout2","to":"slide1","position":"before"}]}`, code: cli.CodeOperationFailed, path: "ops[0].to", detail: "2 times",
			over: map[string][]byte{"ppt/presentation.xml": []byte(strings.Replace(part("ppt/presentation.xml"), `<p14:sldId id="258"/>`, `<p14:sldId id="258"/><p14:sldId id="256"/>`, 1))}},
	} {
		path := testdeck.SlidesLayouts(t)
		if c.over != nil {
			path = layoutsWith(t, c.over)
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
