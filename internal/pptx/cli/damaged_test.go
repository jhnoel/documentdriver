package pptxcli

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// damagedSlide is the zip member the tests below break.
const damagedSlide = "ppt/slides/slide2.xml"

// errorsOf decodes the one errors entry of a failed command's stderr.
func errorsOf(t *testing.T, args []string, code int, stderr []byte) struct{ Code, Path, Message, Detail string } {
	t.Helper()
	var v struct {
		Errors []struct{ Code, Path, Message, Detail string } `json:"errors"`
	}
	if err := json.Unmarshal(stderr, &v); err != nil || code != 1 || len(v.Errors) != 1 {
		t.Fatalf("%v: exit %d %s", args, code, stderr)
	}
	e := v.Errors[0]
	if p := laws.Unexplained(e.Message + " " + e.Detail); p != "" {
		t.Errorf("%v: the error carries %q: %+v", args, p, e)
	}
	return e
}

// TestDamagedSlideMember (contract section 10; libreoffice
// ofz35597-1.pptx and ofz46160-1.pptx): a deck whose slide2 zip member
// is damaged is read with the other slides, at their presentation
// index, and a note at slide2 naming the part; --slide slide2 and an
// operation on slide2 are unreadable_target; an edit elsewhere saves,
// copying the damaged member through when its raw entry can be copied,
// and is invalid_document naming the part when it cannot.
func TestDamagedSlideMember(t *testing.T) {
	dir := t.TempDir()
	props := filepath.Join(dir, "props.json")
	move := filepath.Join(dir, "move.json")
	reorder := filepath.Join(dir, "reorder.json")
	for path, body := range map[string]string{
		reorder: `{"ops":[{"op":"slide.reorder","at":"slide2","to":"slide4","position":"after"}]}`,
		props:   `{"ops":[{"op":"document.set_properties","title":"T"}]}`,
		move:    `{"ops":[{"op":"object.move","at":"slide2/s2","dx":1,"dy":0}]}`,
	} {
		if err := os.WriteFile(path, []byte(body), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	src := testdeck.Slides(t)
	for _, how := range []laws.Damage{laws.DamagedCRC, laws.DamagedHeader} {
		in := laws.Damaged(t, src, damagedSlide, how)
		var stdout, stderr bytes.Buffer
		if code := run([]string{"read", in}, &stdout, &stderr); code != 0 {
			t.Fatalf("damage %d: read: exit %d %s", how, code, stderr.String())
		}
		var r struct {
			Slides []struct {
				Index int
				Slide string
			} `json:"slides"`
			Notes []struct{ At, Reason string } `json:"notes"`
		}
		if err := json.Unmarshal(stdout.Bytes(), &r); err != nil {
			t.Fatal(err)
		}
		var got []string
		for _, s := range r.Slides {
			got = append(got, fmt.Sprintf("%s@%d", s.Slide, s.Index))
		}
		if strings.Join(got, ",") != "slide1@1,slide3@3,slide4@4" {
			t.Errorf("damage %d: read lists %v, want slide1@1,slide3@3,slide4@4", how, got)
		}
		noted := false
		for _, n := range r.Notes {
			if n.At == "slide2" && strings.Contains(n.Reason, damagedSlide+" cannot be read") {
				noted = true
			}
		}
		if !noted {
			t.Errorf("damage %d: no note at slide2 names %s: %+v", how, damagedSlide, r.Notes)
		}
		if p := laws.Unexplained(stdout.String()); p != "" {
			t.Errorf("damage %d: read carries %q", how, p)
		}

		args := []string{"read", in, "--slide", "slide2"}
		stdout.Reset()
		stderr.Reset()
		e := errorsOf(t, args, run(args, &stdout, &stderr), stderr.Bytes())
		if e.Code != "unreadable_target" || e.Path != "--slide" || !strings.Contains(e.Detail, damagedSlide) {
			t.Errorf("damage %d: %v: %+v", how, args, e)
		}

		args = []string{"apply", in, move, "--dry-run"}
		stdout.Reset()
		stderr.Reset()
		e = errorsOf(t, args, run(args, &stdout, &stderr), stderr.Bytes())
		if e.Code != "unreadable_target" || e.Path != "ops[0].at" || !strings.Contains(e.Message+e.Detail, damagedSlide) {
			t.Errorf("damage %d: %v: %+v", how, args, e)
		}

		// Moving slide2 itself reads none of its XML: it applies, and
		// changed lists it with what can be derived (index, address,
		// part).
		args = []string{"apply", in, reorder, "--dry-run"}
		stdout.Reset()
		stderr.Reset()
		if how == laws.DamagedCRC {
			if code := run(args, &stdout, &stderr); code != 0 {
				t.Fatalf("damage %d: %v: exit %d %s", how, args, code, stderr.String())
			}
			if want := `{"index":4,"slide":"slide2","part":"/ppt/slides/slide2.xml"}`; !strings.Contains(stdout.String(), want) {
				t.Errorf("damage %d: %v: changed does not list %s: %s", how, args, want, stdout.String())
			}
		}

		out := filepath.Join(t.TempDir(), "out.pptx")
		args = []string{"apply", in, props, "-o", out}
		stdout.Reset()
		stderr.Reset()
		code := run(args, &stdout, &stderr)
		if how == laws.DamagedHeader {
			e = errorsOf(t, args, code, stderr.Bytes())
			if e.Code != "invalid_document" || !strings.Contains(e.Message, damagedSlide) {
				t.Errorf("damage %d: %v: %+v, want invalid_document naming %s", how, args, e, damagedSlide)
			}
			if _, err := os.Stat(out); !os.IsNotExist(err) {
				t.Errorf("damage %d: a failed apply wrote %s", how, out)
			}
			continue
		}
		if code != 0 {
			t.Fatalf("damage %d: %v: exit %d %s", how, args, code, stderr.String())
		}
		stdout.Reset()
		stderr.Reset()
		if code := run([]string{"read", out}, &stdout, &stderr); code != 0 || !strings.Contains(stdout.String(), damagedSlide+" cannot be read") {
			t.Errorf("damage %d: the output does not keep the damaged member: exit %d %s %s", how, code, stdout.String(), stderr.String())
		}
	}
}

// TestDamagedMemberSave (contract sections 2 and 10): the save path of
// laws.DamagedMemberSave, as the other tools check it.
func TestDamagedMemberSave(t *testing.T) {
	plan := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"document.set_properties","title":"T"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	laws.DamagedMemberSave(t, run, testdeck.Slides(t), plan, damagedSlide)
}

// readNotes runs read on in and returns the slides it lists
// ("slideN@index") and its notes.
func readNotes(t *testing.T, in string) (slides []string, notes []struct{ At, Reason string }) {
	t.Helper()
	var stdout, stderr bytes.Buffer
	if code := run([]string{"read", in}, &stdout, &stderr); code != 0 {
		t.Fatalf("read: exit %d %s", code, stderr.String())
	}
	var r struct {
		Slides []struct {
			Index int
			Slide string
		} `json:"slides"`
		Notes []struct{ At, Reason string } `json:"notes"`
	}
	if err := json.Unmarshal(stdout.Bytes(), &r); err != nil {
		t.Fatal(err)
	}
	if p := laws.Unexplained(stdout.String()); p != "" {
		t.Errorf("read carries %q", p)
	}
	for _, s := range r.Slides {
		slides = append(slides, fmt.Sprintf("%s@%d", s.Slide, s.Index))
	}
	return slides, r.Notes
}

// TestMissingSlidePart (contract section 10; hunt5 finding 1,
// pptx-no-slide1.pptx): a slide the presentation lists whose part is
// not in the package is left out of read's slides with a note at its
// address, not dropped silently.
func TestMissingSlidePart(t *testing.T) {
	in := laws.WithoutParts(t, testdeck.Slides(t), damagedSlide)
	slides, notes := readNotes(t, in)
	if strings.Join(slides, ",") != "slide1@1,slide3@2,slide4@3" {
		t.Errorf("read lists %v", slides)
	}
	noted := false
	for _, n := range notes {
		noted = noted || n.At == "slide2" && strings.Contains(n.Reason, damagedSlide+" is not in the package")
	}
	if !noted {
		t.Errorf("no note at slide2 says %s is missing: %+v", damagedSlide, notes)
	}
}

// TestDuplicateMalformedNotes (contract section 10; hunt5 finding 2b,
// pptx-trunc-notes.pptx): slide.duplicate of a slide whose notes slide
// is not well formed cannot make the copy; it is unreadable_target at
// ops[0].at naming the part, refused at the operation, not io at save.
func TestDuplicateMalformedNotes(t *testing.T) {
	const notes = "ppt/notesSlides/notesSlide1.xml"
	in := laws.WithParts(t, testdeck.Slides(t), map[string]string{notes: "<p:notes>\n<p:cSld"})
	plan := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"slide.duplicate","at":"slide2"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	args := []string{"apply", in, plan, "--dry-run"}
	var stdout, stderr bytes.Buffer
	e := errorsOf(t, args, run(args, &stdout, &stderr), stderr.Bytes())
	if e.Code != "unreadable_target" || e.Path != "ops[0].at" || !strings.Contains(e.Message+" "+e.Detail, notes+" is not well-formed XML") {
		t.Errorf("%+v, want unreadable_target at ops[0].at naming %s", e, notes)
	}
}

// TestMalformedSlideOps (contract section 10; hunt5 finding 2b,
// pptx-trunc-slide1.pptx): on a deck whose slide2 is not well formed,
// slide.reorder of slide2 needs none of its XML and applies (it was io
// at save); object.move on it is unreadable_target
// at ops[0].at naming the part and line, without the opc: chain.
func TestMalformedSlideOps(t *testing.T) {
	in := laws.WithParts(t, testdeck.Slides(t), map[string]string{damagedSlide: "<p:sld>\n<p:cSld"})
	dir := t.TempDir()
	for _, c := range []struct{ plan, code string }{
		{`{"ops":[{"op":"slide.reorder","at":"slide2","to":"slide4","position":"after"}]}`, ""},
		{`{"ops":[{"op":"object.move","at":"slide2/s2","dx":1,"dy":0}]}`, "unreadable_target"},
	} {
		plan := filepath.Join(dir, "plan.json")
		if err := os.WriteFile(plan, []byte(c.plan), 0o600); err != nil {
			t.Fatal(err)
		}
		args := []string{"apply", in, plan, "--dry-run"}
		var stdout, stderr bytes.Buffer
		code := run(args, &stdout, &stderr)
		if c.code == "" {
			if code != 0 {
				t.Errorf("%s: exit %d %s", c.plan, code, stderr.String())
			}
			continue
		}
		e := errorsOf(t, args, code, stderr.Bytes())
		if e.Code != c.code || e.Path != "ops[0].at" || !strings.Contains(e.Detail, damagedSlide+" is not well-formed XML (line 2: ") {
			t.Errorf("%s: %+v", c.plan, e)
		}
	}
}

// TestNoContentTypes (contract section 10; hunt5 finding 7,
// pptx-no-ct.pptx; as xlsx does): a deck without [Content_Types].xml
// is read with a note at the stream saying so; an edit that registers
// no part applies, copying the defect through; slide.duplicate, which
// must register its copy, and document.set_properties adding a core
// properties part are unreadable_target.
func TestNoContentTypes(t *testing.T) {
	in := laws.WithoutParts(t, testdeck.Slides(t), "[Content_Types].xml")
	slides, notes := readNotes(t, in)
	if len(slides) != 4 {
		t.Errorf("read lists %v, want four slides", slides)
	}
	noted := false
	for _, n := range notes {
		noted = noted || n.At == "[Content_Types].xml" && strings.Contains(n.Reason, "no content types stream")
	}
	if !noted {
		t.Errorf("no note at [Content_Types].xml: %+v", notes)
	}
	dir := t.TempDir()
	for _, c := range []struct{ plan, code, path string }{
		{`{"ops":[{"op":"object.move","at":"slide2/s2","dx":1,"dy":0}]}`, "", ""},
		{`{"ops":[{"op":"slide.reorder","at":"slide2","to":"slide4","position":"after"}]}`, "", ""},
		{`{"ops":[{"op":"slide.duplicate","at":"slide3"}]}`, "unreadable_target", "ops[0].at"},
		// The deck has no core properties part: one must be added.
		{`{"ops":[{"op":"document.set_properties","title":"T"}]}`, "unreadable_target", "ops[0]"},
	} {
		plan := filepath.Join(dir, "plan.json")
		if err := os.WriteFile(plan, []byte(c.plan), 0o600); err != nil {
			t.Fatal(err)
		}
		args := []string{"apply", in, plan, "--dry-run"}
		var stdout, stderr bytes.Buffer
		code := run(args, &stdout, &stderr)
		if c.code == "" {
			if code != 0 {
				t.Errorf("%s: exit %d %s", c.plan, code, stderr.String())
			}
			continue
		}
		if e := errorsOf(t, args, code, stderr.Bytes()); e.Code != c.code || e.Path != c.path || !strings.Contains(e.Detail, "content types") {
			t.Errorf("%s: %+v", c.plan, e)
		}
	}
}

// TestMalformedSlideNotes (ruling A10; contract section 10):
// slide.set_speaker_notes needs only the slide's relationships and its notes
// slide, not the slide's own XML, so on a slide whose part is not well
// formed it applies: with a notes slide (slide2 of the notes fixture,
// whose notes slide has a body) it writes that notes slide alone, and
// changed lists the slide with what can be derived (index, slide,
// part); without one (slide1) it makes the notes slide, writing the
// slide's relationships and the content types too. With the slide's
// relationships unreadable it is unreadable_target at ops[0].at.
func TestMalformedSlideNotes(t *testing.T) {
	const notes = "<p>Said aloud</p>"
	src := testdeck.Notes(t)
	dir := t.TempDir()
	for _, c := range []struct {
		name, slide string
		over        map[string]string
		parts       []string
		code        string
	}{
		{"with a notes slide", "slide2", map[string]string{"ppt/slides/slide2.xml": "<p:sld>\n<p:cSld"},
			[]string{"/ppt/notesSlides/notesSlide1.xml"}, ""},
		{"without a notes slide", "slide1", map[string]string{"ppt/slides/slide1.xml": "<p:sld>\n<p:cSld"},
			[]string{"/[Content_Types].xml", "/ppt/notesSlides/_rels/notesSlide4.xml.rels", "/ppt/notesSlides/notesSlide4.xml", "/ppt/slides/_rels/slide1.xml.rels"}, ""},
		{"relationships unreadable", "slide2", map[string]string{"ppt/slides/slide2.xml": "<p:sld>\n<p:cSld", "ppt/slides/_rels/slide2.xml.rels": "<Relationships>\n<Rel"},
			nil, "unreadable_target"},
	} {
		in := laws.WithParts(t, src, c.over)
		plan := filepath.Join(dir, "plan.json")
		if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"slide.set_speaker_notes","at":"`+c.slide+`","html":"`+notes+`"}]}`), 0o600); err != nil {
			t.Fatal(err)
		}
		out := filepath.Join(dir, c.slide+".pptx")
		args := []string{"apply", in, plan, "-o", out, "--changed", "full"}
		var stdout, stderr bytes.Buffer
		code := run(args, &stdout, &stderr)
		if c.code != "" {
			e := errorsOf(t, args, code, stderr.Bytes())
			if e.Code != c.code || e.Path != "ops[0].at" || !strings.Contains(e.Detail, "slide2.xml.rels") {
				t.Errorf("%s: %+v, want %s at ops[0].at naming the relationships part", c.name, e, c.code)
			}
			continue
		}
		if code != 0 {
			t.Fatalf("%s: exit %d %s", c.name, code, stderr.String())
		}
		var res struct {
			Changed []json.RawMessage `json:"changed"`
			Parts   []string          `json:"parts"`
		}
		if err := json.Unmarshal(stdout.Bytes(), &res); err != nil {
			t.Fatal(err)
		}
		if got := strings.Join(res.Parts, " "); got != strings.Join(c.parts, " ") {
			t.Errorf("%s: parts %s, want %s", c.name, got, strings.Join(c.parts, " "))
		}
		want := `{"index":` + strings.TrimPrefix(c.slide, "slide") + `,"slide":"` + c.slide + `","part":"/ppt/slides/` + c.slide + `.xml"}`
		if len(res.Changed) != 1 || string(res.Changed[0]) != want {
			t.Errorf("%s: changed %s, want %s", c.name, res.Changed, want)
		}
		// read cannot show the notes of a slide it cannot read: the notes
		// slide written holds them.
		notesPart := c.parts[0]
		if c.slide == "slide1" {
			notesPart = c.parts[2]
		}
		if got := partText(t, out, notesPart); !strings.Contains(got, "Said aloud") {
			t.Errorf("%s: %s does not hold the notes: %s", c.name, notesPart, got)
		}
	}
}

// partText returns the bytes of the part name (/ppt/...) of the
// package at path, "" when it has no such part.
func partText(t *testing.T, path, name string) string {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	pt, err := p.Part(name)
	if err != nil {
		return ""
	}
	b, err := pt.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}
