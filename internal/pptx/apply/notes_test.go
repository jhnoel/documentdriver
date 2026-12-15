package apply

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
	"github.com/jhnoel/documentdriver/internal/render"
	"github.com/jhnoel/documentdriver/internal/soffice"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// Speaker notes end to end through Run and the slide list, on the notes
// fixture (testdeck.Notes): slide2 has notes, slide4 an empty notes
// body, slide3 a notes slide without a body placeholder, and slide1 none.

// summary returns the deck's slide list as `pptx read` prints it.
func summary(t *testing.T, path string) string {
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
	list, err := d.List()
	if err != nil {
		t.Fatal(err)
	}
	lays, om := d.Layouts()
	b, err := view.SlideList(list, lays, nil, om, "")
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// slide2Notes is slide2's notes as read lists them.
const slide2Notes = `"speaker_notes":"<p lang=\"en-US\">Speaker <b>notes</b></p><p lang=\"en-US\"><span style=\"color:var(--accent1)\">in accent one</span></p>"`

// TestNotesRead: the slide list shows the body placeholder's text of
// each notes slide that has one (not the slide number placeholder's),
// nothing for a slide without a notes slide, and a note for a notes
// slide without a body placeholder.
func TestNotesRead(t *testing.T) {
	got := summary(t, testdeck.Notes(t))
	for _, want := range []string{
		`{"index":1,"slide":"slide1","part":"/ppt/slides/slide1.xml","title":"","objects":4}`,
		`{"index":2,"slide":"slide2","part":"/ppt/slides/slide2.xml","title":"","objects":3,` + slide2Notes + `}`,
		`{"index":3,"slide":"slide3","part":"/ppt/slides/slide3.xml","title":"","objects":1}`,
		`{"index":4,"slide":"slide4","part":"/ppt/slides/slide4.xml","title":"","objects":1,"speaker_notes":"<p></p>"}`,
		`{"at":"slide3","reason":"notes: the notes slide has no body placeholder (p:ph type=\"body\") to hold its text"}`,
	} {
		if !strings.Contains(got, want) {
			t.Errorf("slide list lacks %s:\n%s", want, got)
		}
	}
	// A deck without notes slides reads as before: no speaker_notes keys, no
	// notes entries.
	if got := summary(t, testdeck.Minimal(t)); strings.Contains(got, `"speaker_notes":"`) || !strings.Contains(got, `"notes": []`) {
		t.Errorf("minimal deck:\n%s", got)
	}
}

// TestSetNotes: slide.set_speaker_notes rewrites only the notes slide's body
// placeholder, read shows the value back, changed lists the slide as
// read lists it, writing read's value back writes nothing, and "" empties
// the notes.
func TestSetNotes(t *testing.T) {
	path := testdeck.Notes(t)
	before := deckParts(t, path)
	res, err := Run(path, []byte(`{"ops":[{"op":"slide.set_speaker_notes","at":"slide2","html":"<p>New <i>notes</i></p>"}]}`), Options{})
	if err != nil {
		t.Fatal(err)
	}
	if got := strings.Join(res.Parts, " "); got != "/ppt/notesSlides/notesSlide1.xml" {
		t.Errorf("parts %s", got)
	}
	if len(res.Changed) != 1 || string(res.Changed[0]) != `{"index":2,"slide":"slide2","part":"/ppt/slides/slide2.xml","title":"","objects":3,"speaker_notes":"<p>New <i>notes</i></p>"}` {
		t.Errorf("changed %s", res.Changed)
	}
	after := deckParts(t, path)
	ns := after["/ppt/notesSlides/notesSlide1.xml"]
	if !strings.Contains(ns, `type="slidenum"><a:rPr lang="en-US"/><a:t>2</a:t></a:fld>`) || !strings.Contains(ns, `<a:t>New </a:t>`) {
		t.Errorf("notes slide:\n%s", ns)
	}
	for n, b := range before {
		if n != "/ppt/notesSlides/notesSlide1.xml" && after[n] != b {
			t.Errorf("untargeted part %s changed", n)
		}
	}
	if !strings.Contains(summary(t, path), `"speaker_notes":"<p>New <i>notes</i></p>"`) {
		t.Error("read does not show the notes set")
	}

	// Read's value back is a no-op, and so is "" on a slide without a
	// notes slide.
	path = testdeck.Notes(t)
	raw, _ := os.ReadFile(path)
	plan := `{"ops":[{"op":"slide.set_speaker_notes","at":"slide2","html":` + strings.TrimPrefix(slide2Notes, `"speaker_notes":`) + `},{"op":"slide.set_speaker_notes","at":"slide4","html":"<p></p>"},{"op":"slide.set_speaker_notes","at":"slide1","html":""}]}`
	res, err = Run(path, []byte(plan), Options{})
	if err != nil {
		t.Fatal(err)
	}
	if len(res.Parts) != 0 || len(res.Changed) != 0 || res.Saved != "" {
		t.Errorf("identity plan wrote: parts %v changed %s", res.Parts, res.Changed)
	}
	if after, _ := os.ReadFile(path); string(after) != string(raw) {
		t.Error("identity plan changed the deck")
	}

	// "" empties the notes to one empty paragraph.
	if _, err := Run(path, []byte(`{"ops":[{"op":"slide.set_speaker_notes","at":"slide2","html":""}]}`), Options{}); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(summary(t, path), `"slide":"slide2","part":"/ppt/slides/slide2.xml","title":"","objects":3,"speaker_notes":"<p></p>"}`) {
		t.Errorf("after \"\":\n%s", summary(t, path))
	}
}

// TestSetNotesCreate: a slide without a notes slide gets one, as
// PowerPoint lays one out (slide image and body placeholders), related
// to the notes master and back to the slide, the slide to it, with its
// content type; nothing else changes.
func TestSetNotesCreate(t *testing.T) {
	path := testdeck.Notes(t)
	before := deckParts(t, path)
	res, err := Run(path, []byte(`{"ops":[{"op":"slide.set_speaker_notes","at":"slide1","html":"<p>Made <b>here</b></p>"}]}`), Options{})
	if err != nil {
		t.Fatal(err)
	}
	want := "/[Content_Types].xml /ppt/notesSlides/_rels/notesSlide4.xml.rels /ppt/notesSlides/notesSlide4.xml /ppt/slides/_rels/slide1.xml.rels"
	if got := strings.Join(res.Parts, " "); got != want {
		t.Errorf("parts %s, want %s", got, want)
	}
	if len(res.Changed) != 1 || !strings.HasSuffix(string(res.Changed[0]), `"slide":"slide1","part":"/ppt/slides/slide1.xml","title":"","objects":4,"speaker_notes":"<p>Made <b>here</b></p>"}`) {
		t.Errorf("changed %s", res.Changed)
	}
	after := deckParts(t, path)
	ns := after["/ppt/notesSlides/notesSlide4.xml"]
	for _, w := range []string{
		`<p:cNvPr id="2" name="Slide Image Placeholder 1"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldImg"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>`,
		`<p:cNvPr id="3" name="Notes Placeholder 2"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Made </a:t></a:r><a:r><a:rPr b="1"/><a:t>here</a:t></a:r>`,
	} {
		if !strings.Contains(ns, w) {
			t.Errorf("new notes slide lacks %s:\n%s", w, ns)
		}
	}
	if r := after["/ppt/notesSlides/_rels/notesSlide4.xml.rels"]; !strings.Contains(r, `<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster" Target="../notesMasters/notesMaster1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="../slides/slide1.xml"/>`) {
		t.Errorf("notes slide relationships: %s", r)
	}
	if r := after["/ppt/slides/_rels/slide1.xml.rels"]; !strings.Contains(r, `Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide4.xml"/>`) {
		t.Errorf("slide relationships: %s", r)
	}
	if ct := after["/[Content_Types].xml"]; !strings.Contains(ct, `<Override PartName="/ppt/notesSlides/notesSlide4.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml"/>`) {
		t.Errorf("content types: %s", ct)
	}
	for n, b := range before {
		if !strings.Contains(want, n) && after[n] != b {
			t.Errorf("untargeted part %s changed", n)
		}
	}
	if !strings.Contains(summary(t, path), `"speaker_notes":"<p>Made <b>here</b></p>"`) {
		t.Error("read does not show the notes made")
	}
}

// TestSetNotesSequence: notes set in one plan beside slide.duplicate and
// slide.delete: a copy made after the notes takes them in a notes slide
// of its own, which outlives the original's when the original is
// deleted, notes set on a copy go to the copy's notes slide only, and a
// deleted slide is not_found.
func TestSetNotesSequence(t *testing.T) {
	path := testdeck.Notes(t)
	before := deckParts(t, path)
	res, err := Run(path, []byte(`{"ops":[
		{"op":"slide.set_speaker_notes","at":"slide1","html":"<p>One</p>"},
		{"op":"slide.duplicate","at":"slide1"},
		{"op":"slide.duplicate","at":"slide2"},
		{"op":"slide.set_speaker_notes","at":"slide6","html":"<p>Copy</p>"},
		{"op":"slide.delete","at":"slide1"}]}`), Options{})
	if err != nil {
		t.Fatal(err)
	}
	got := summary(t, path)
	for _, w := range []string{
		`"slide":"slide5","part":"/ppt/slides/slide5.xml","title":"","objects":4,"speaker_notes":"<p>One</p>"}`,
		`"slide":"slide2","part":"/ppt/slides/slide2.xml","title":"","objects":3,` + slide2Notes + `}`,
		`"slide":"slide6","part":"/ppt/slides/slide6.xml","title":"","objects":3,"speaker_notes":"<p>Copy</p>"}`,
	} {
		if !strings.Contains(got, w) {
			t.Errorf("slide list lacks %s:\n%s", w, got)
		}
	}
	if strings.Contains(got, `"slide1"`) {
		t.Errorf("slide1 is still listed:\n%s", got)
	}
	after := deckParts(t, path)
	if _, ok := after["/ppt/notesSlides/notesSlide4.xml"]; ok {
		t.Error("slide1's notes slide, made in the plan, survived its slide")
	}
	if _, ok := after["/ppt/notesSlides/notesSlide5.xml"]; !ok {
		t.Error("slide5's notes slide went with slide1's")
	}
	if after["/ppt/notesSlides/notesSlide1.xml"] != before["/ppt/notesSlides/notesSlide1.xml"] {
		t.Error("slide2's notes slide changed when its copy's notes were set")
	}
	if strings.Join(res.Deleted, " ") != "slide1" {
		t.Errorf("deleted %v", res.Deleted)
	}
	_, err = Run(path, []byte(`{"ops":[{"op":"slide.delete","at":"slide5"},{"op":"slide.set_speaker_notes","at":"slide5","html":"x"}]}`), Options{})
	var e *cli.Error
	if !errors.As(err, &e) || e.Code != cli.CodeNotFound || e.Path != "ops[1].at" {
		t.Errorf("notes on a deleted slide: %v", err)
	}
}

// TestSetNotesAfterSlideAdd: slide.add's new slide has no notes slide,
// so read shows no notes for it; slide.set_speaker_notes on a slide slide.add
// made earlier in the same plan makes it one, related to that slide, and
// changed lists both new slides as read lists them.
func TestSetNotesAfterSlideAdd(t *testing.T) {
	path := testdeck.Notes(t)
	res, err := Run(path, []byte(`{"ops":[
		{"op":"slide.add","layout":"slideLayout1"},
		{"op":"slide.add","layout":"slideLayout1"},
		{"op":"slide.set_speaker_notes","at":"slide6","html":"<p>Added</p>"}]}`), Options{})
	if err != nil {
		t.Fatal(err)
	}
	got := summary(t, path)
	var five, six string
	for _, c := range res.Changed {
		switch {
		case strings.Contains(string(c), `"slide":"slide5"`):
			five = string(c)
		case strings.Contains(string(c), `"slide":"slide6"`):
			six = string(c)
		}
	}
	if len(res.Changed) != 2 || five == "" || six == "" {
		t.Fatalf("changed %s", res.Changed)
	}
	if strings.Contains(five, `"speaker_notes"`) {
		t.Errorf("slide.add's slide shows notes in changed: %s", five)
	}
	if !strings.HasSuffix(six, `"speaker_notes":"<p>Added</p>"}`) {
		t.Errorf("changed lacks the notes set on the added slide: %s", six)
	}
	if !strings.Contains(got, five) || !strings.Contains(got, six) {
		t.Errorf("slide list differs from changed:\n%s\n%s\n%s", got, five, six)
	}
	after := deckParts(t, path)
	if r := after["/ppt/slides/_rels/slide5.xml.rels"]; strings.Contains(r, "notesSlide") {
		t.Errorf("slide.add's slide has a notes slide: %s", r)
	}
	if r := after["/ppt/notesSlides/_rels/notesSlide4.xml.rels"]; !strings.Contains(r, `Target="../slides/slide6.xml"`) {
		t.Errorf("the new notes slide is not related to the added slide: %q", r)
	}
	if r := after["/ppt/slides/_rels/slide6.xml.rels"]; !strings.Contains(r, `Target="../notesSlides/notesSlide4.xml"`) {
		t.Errorf("the added slide is not related to its notes slide: %s", r)
	}
}

// TestSetNotesRefusals: a deck without a notes master, a notes master
// without a body placeholder, a notes slide without one, a notes slide
// that cannot be read, a missing html field and bad html; the deck is
// untouched each time.
func TestSetNotesRefusals(t *testing.T) {
	notesWith := func(over map[string][]byte) string {
		all := map[string][]byte{}
		for n, b := range deckParts(t, testdeck.Notes(t)) {
			all[strings.TrimPrefix(n, "/")] = []byte(b)
		}
		for n, b := range over {
			all[n] = b
		}
		return testdeck.MinimalWith(t, all)
	}
	for _, c := range []struct {
		name, plan, code, path, msg string
		deck                        func() string
	}{
		{name: "no notes master", deck: func() string { return testdeck.Minimal(t) }, plan: `{"ops":[{"op":"slide.set_speaker_notes","at":"slide1","html":"x"}]}`,
			code: cli.CodeOperationFailed, path: "ops[0].at", msg: "no notes master"},
		{name: "master without body", deck: func() string { return testdeck.Slides(t) }, plan: `{"ops":[{"op":"slide.set_speaker_notes","at":"slide1","html":"x"}]}`,
			code: cli.CodeOperationFailed, path: "ops[0].at", msg: "no body placeholder"},
		{name: "notes slide without body", deck: func() string { return testdeck.Notes(t) }, plan: `{"ops":[{"op":"slide.set_speaker_notes","at":"slide3","html":"x"}]}`,
			code: cli.CodeOperationFailed, path: "ops[0].at", msg: "no body placeholder"},
		{name: "unreadable notes slide", deck: func() string {
			return notesWith(map[string][]byte{"ppt/notesSlides/notesSlide1.xml": []byte("<p:notes")})
		}, plan: `{"ops":[{"op":"slide.set_speaker_notes","at":"slide2","html":"x"}]}`, code: cli.CodeUnreadableTarget, path: "ops[0].at"},
		{name: "unknown slide", deck: func() string { return testdeck.Notes(t) }, plan: `{"ops":[{"op":"slide.set_speaker_notes","at":"slide9","html":"x"}]}`,
			code: cli.CodeNotFound, path: "ops[0].at"},
		{name: "no html", deck: func() string { return testdeck.Notes(t) }, plan: `{"ops":[{"op":"slide.set_speaker_notes","at":"slide2"}]}`,
			code: cli.CodeInvalidOperation, path: "ops[0]"},
		{name: "bad html", deck: func() string { return testdeck.Notes(t) }, plan: `{"ops":[{"op":"slide.set_speaker_notes","at":"slide2","html":"<div>x</div>"}]}`,
			code: cli.CodeInvalidOperation, path: "ops[0].html"},
		{name: "object address", deck: func() string { return testdeck.Notes(t) }, plan: `{"ops":[{"op":"slide.set_speaker_notes","at":"slide2/s2","html":"x"}]}`,
			code: cli.CodeInvalidOperation, path: "ops[0].at"},
		{name: "fails later", deck: func() string { return testdeck.Notes(t) }, plan: `{"ops":[{"op":"slide.set_speaker_notes","at":"slide1","html":"x"},{"op":"slide.set_speaker_notes","at":"slide3","html":"x"}]}`,
			code: cli.CodeOperationFailed, path: "ops[1].at"},
	} {
		path := c.deck()
		before, _ := os.ReadFile(path)
		_, err := Run(path, []byte(c.plan), Options{})
		var e *cli.Error
		var es cli.Errors
		if errors.As(err, &es) && len(es) > 0 {
			e = es[0]
		}
		if e == nil && !errors.As(err, &e) || e.Code != c.code || !strings.HasPrefix(e.Path, c.path) || !strings.Contains(e.Message+e.Detail, c.msg) {
			t.Errorf("%s: %v (%+v)", c.name, err, e)
		}
		if after, _ := os.ReadFile(path); string(after) != string(before) {
			t.Errorf("%s: the deck changed", c.name)
		}
	}
}

// TestNotesLibreOffice exports the notes pages of a deck whose notes
// slide.set_speaker_notes made to PDF with headless LibreOffice and finds the
// notes text on the slide's notes page. LibreOffice import is a render
// check, not proof that PowerPoint opens the file. It skips without
// LibreOffice or pdftotext.
func TestNotesLibreOffice(t *testing.T) {
	r, err := render.New(os.Getenv("PPTX_SOFFICE"))
	if err != nil {
		t.Skipf("no LibreOffice: %v", err)
	}
	defer r.Close()
	pdftotext := soffice.Find("", "pdftotext", "/opt/homebrew/bin/pdftotext", "/usr/local/bin/pdftotext")
	if pdftotext == "" {
		t.Skip("no pdftotext")
	}
	path := testdeck.Notes(t)
	if _, err := Run(path, []byte(`{"ops":[{"op":"slide.set_speaker_notes","at":"slide1","html":"<p>Made by set notes</p>"},{"op":"slide.set_speaker_notes","at":"slide2","html":"<p>Changed by set notes</p>"}]}`), Options{}); err != nil {
		t.Fatal(err)
	}
	pdf, err := r.Convert(path, "deck.pptx", `pdf:impress_pdf_Export:{"ExportNotesPages":{"type":"boolean","value":"true"},"ExportOnlyNotesPages":{"type":"boolean","value":"true"}}`, 2*time.Minute)
	if err != nil {
		t.Fatal(err)
	}
	txt := filepath.Join(t.TempDir(), "notes.txt")
	if _, err := soffice.Run(time.Minute, "", pdftotext, "-layout", pdf, txt); err != nil {
		t.Fatal(err)
	}
	b, err := os.ReadFile(txt) //nolint:gosec // G304: the test's own temporary file
	if err != nil {
		t.Fatal(err)
	}
	pages := strings.Split(string(b), "\f")
	if len(pages) < 2 || !strings.Contains(pages[0], "Made by set notes") || !strings.Contains(pages[1], "Changed by set notes") {
		t.Errorf("notes pages:\n%s", b)
	}
}
