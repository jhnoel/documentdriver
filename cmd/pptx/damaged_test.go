package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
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
