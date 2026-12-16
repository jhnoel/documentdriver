package pptxcli

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// aliasResult is what the slide alias tests read of an edit result.
type aliasResult struct {
	Aliases map[string]string `json:"aliases"`
	Changed []map[string]any  `json:"changed"`
	Deleted []string          `json:"deleted"`
	Parts   []string          `json:"parts"`
}

// applyPlan writes plan beside a fresh copy of deck, applies it to that
// copy and returns the copy and the decoded result; the plan must
// apply.
func applyPlan(t *testing.T, deck, plan string) (string, aliasResult, string) {
	t.Helper()
	p := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(p, []byte(plan), 0o644); err != nil {
		t.Fatal(err)
	}
	out := runOK(t, "apply", deck, p)
	var res aliasResult
	if err := json.Unmarshal([]byte(out), &res); err != nil {
		t.Fatalf("%v\n%s", err, out)
	}
	return deck, res, out
}

// TestSlideAliases: slide.add and slide.duplicate take as (ruling E3);
// $name is a slide address wherever one is taken and the first segment
// of an object address ($name/s2), and the result's aliases gives the
// slide it got.
func TestSlideAliases(t *testing.T) {
	t.Run("add then object.add at $n", func(t *testing.T) {
		deck, res, out := applyPlan(t, testdeck.SlidesLayouts(t), `{"ops": [
		  {"op": "slide.add", "layout": "slideLayout2", "as": "n"},
		  {"op": "object.add", "at": "$n", "as": "box", "kind": "shape", "name": "Box", "geom": "rect", "box": [10, 10, 50, 50]},
		  {"op": "text.set", "at": "$n/s2", "html": "<p>Made</p>"}]}`)
		if len(res.Aliases) != 2 || res.Aliases["n"] != "slide5" || res.Aliases["box"] != "slide5/s4" {
			t.Fatalf("aliases %v\n%s", res.Aliases, out)
		}
		slide := runOK(t, "read", deck, "--slide", "slide5")
		if !strings.Contains(slide, `"name":"Box"`) || !strings.Contains(slide, "Made") {
			t.Fatalf("slide5 lacks the shape or the text:\n%s", slide)
		}
	})
	t.Run("duplicate then text.set at $d/s2", func(t *testing.T) {
		deck, res, out := applyPlan(t, testdeck.SlidesLayouts(t), `{"ops": [
		  {"op": "slide.duplicate", "at": "slide1", "as": "d"},
		  {"op": "text.set", "at": "$d/s2", "html": "<p>Copy</p>"},
		  {"op": "slide.reorder", "at": "$d", "to": "slide4", "position": "after"}]}`)
		if len(res.Aliases) != 1 || res.Aliases["d"] != "slide5" {
			t.Fatalf("aliases %v\n%s", res.Aliases, out)
		}
		list := runOK(t, "read", deck)
		var l struct {
			Slides []map[string]any `json:"slides"`
		}
		if err := json.Unmarshal([]byte(list), &l); err != nil || len(l.Slides) != 5 || l.Slides[4]["slide"] != "slide5" {
			t.Fatalf("slide list: %v\n%s", err, list)
		}
		if orig := runOK(t, "read", deck, "--slide", "slide1"); strings.Contains(orig, "Copy") {
			t.Fatalf("slide1 changed:\n%s", orig)
		}
		if cp := runOK(t, "read", deck, "--slide", "slide5"); !strings.Contains(cp, "Copy") {
			t.Fatalf("the copy lacks the text:\n%s", cp)
		}
	})
	t.Run("add then delete $n", func(t *testing.T) {
		deck := testdeck.SlidesLayouts(t)
		before, err := os.ReadFile(deck)
		if err != nil {
			t.Fatal(err)
		}
		_, res, out := applyPlan(t, deck, `{"ops": [
		  {"op": "slide.add", "layout": "slideLayout2", "as": "n"},
		  {"op": "object.add", "at": "$n", "as": "box", "kind": "shape", "name": "Box", "geom": "rect", "box": [10, 10, 50, 50]},
		  {"op": "slide.delete", "at": "$n"}]}`)
		if res.Aliases == nil || len(res.Aliases) != 0 || res.Deleted == nil || len(res.Deleted) != 0 || res.Parts == nil || len(res.Parts) != 0 {
			t.Fatalf("want aliases {}, deleted [], parts []:\n%s", out)
		}
		if after, _ := os.ReadFile(deck); !bytes.Equal(before, after) {
			t.Fatal("a plan that nets nothing wrote the deck")
		}
	})
	t.Run("an alias on a deleted slide is not_found", func(t *testing.T) {
		deck := testdeck.SlidesLayouts(t)
		plan := filepath.Join(t.TempDir(), "plan.json")
		if err := os.WriteFile(plan, []byte(`{"ops": [
		  {"op": "slide.add", "layout": "slideLayout2", "as": "n"},
		  {"op": "slide.delete", "at": "$n"},
		  {"op": "text.set", "at": "$n/s2", "html": "<p>x</p>"}]}`), 0o644); err != nil {
			t.Fatal(err)
		}
		code, errs := runErr(t, "apply", deck, plan, "--dry-run")
		if code != 1 || len(errs) != 1 || errs[0].Code != cli.CodeNotFound || errs[0].Path != "ops[2].at" || !strings.Contains(errs[0].Message, "$n") {
			t.Fatalf("exit %d %+v", code, errs)
		}
	})
}

// TestSlideAliasRefusals: an alias used before an operation makes it, or
// made twice, is invalid_operation with the plan, every fault together
// and before the deck is opened; an object alias is not a slide, and a
// slide alias is followed by an object id only.
func TestSlideAliasRefusals(t *testing.T) {
	plan := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops": [
	  {"op": "object.add", "at": "$n", "kind": "shape", "name": "A", "geom": "rect", "box": [0, 0, 9, 9]},
	  {"op": "slide.add", "layout": "slideLayout2", "as": "n"},
	  {"op": "slide.duplicate", "at": "slide1", "as": "n"},
	  {"op": "object.add", "at": "slide1", "as": "n", "kind": "shape", "name": "B", "geom": "rect", "box": [0, 0, 9, 9]},
	  {"op": "object.add", "at": "slide1", "as": "o", "kind": "shape", "name": "C", "geom": "rect", "box": [0, 0, 9, 9]},
	  {"op": "slide.delete", "at": "$o"},
	  {"op": "object.move", "at": "$n", "dx": 1},
	  {"op": "object.move", "at": "$n/zz", "dx": 1},
	  {"op": "object.move", "at": "$o/s2", "dx": 1},
	  {"op": "slide.reorder", "at": "$later", "to": "$n", "position": "after"},
	  {"op": "slide.add", "layout": "slideLayout2", "as": "bad name"}]}`), 0o644); err != nil {
		t.Fatal(err)
	}
	code, errs := runErr(t, "apply", filepath.Join(t.TempDir(), "missing.pptx"), plan)
	var got []string
	for _, e := range errs {
		got = append(got, e.Code+" "+e.Path)
	}
	want := []string{
		"invalid_operation ops[0].at", "invalid_operation ops[2].as", "invalid_operation ops[3].as",
		"invalid_operation ops[5].at", "invalid_operation ops[6].at", "invalid_operation ops[7].at",
		"invalid_operation ops[8].at", "invalid_operation ops[9].at", "invalid_operation ops[10].as",
	}
	if code != 1 || strings.Join(got, "; ") != strings.Join(want, "; ") {
		t.Fatalf("exit %d\n got %v\nwant %v\n%+v", code, got, want, errs)
	}
}

// TestSpeakerNotesName: read shows a slide's speaker notes as
// speaker_notes (owner decision on E3), beside the top-level notes list
// of what read left out, which keeps its name; the operation is
// slide.set_speaker_notes, and slide.set_notes is an unknown operation.
func TestSpeakerNotesName(t *testing.T) {
	deck := testdeck.Notes(t)
	list := runOK(t, "read", deck)
	var l struct {
		Slides []map[string]json.RawMessage `json:"slides"`
		Notes  []map[string]string          `json:"notes"`
	}
	if err := json.Unmarshal([]byte(list), &l); err != nil || len(l.Slides) != 4 {
		t.Fatalf("%v\n%s", err, list)
	}
	if _, old := l.Slides[1]["notes"]; old || l.Slides[1]["speaker_notes"] == nil {
		t.Fatalf("slide2's speaker notes are not under speaker_notes:\n%s", list)
	}
	if l.Notes == nil {
		t.Fatalf("the top-level notes list is gone:\n%s", list)
	}
	if h := runOK(t, "help", "slide.set_speaker_notes"); !strings.Contains(h, "slide.set_speaker_notes") || !strings.Contains(h, "html") {
		t.Fatalf("help slide.set_speaker_notes:\n%s", h)
	}
	if code, errs := runErr(t, "help", "slide.set_notes"); code == 0 || len(errs) != 1 {
		t.Fatalf("help slide.set_notes: exit %d %+v", code, errs)
	}
	plan := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops": [{"op": "slide.set_notes", "at": "slide1", "html": "<p>x</p>"}]}`), 0o644); err != nil {
		t.Fatal(err)
	}
	code, errs := runErr(t, "apply", deck, plan, "--dry-run")
	if code != 1 || len(errs) != 1 || errs[0].Code != cli.CodeInvalidPlan || errs[0].Path != "ops[0].op" {
		t.Fatalf("slide.set_notes: exit %d %+v", code, errs)
	}
	// changed shows the copy as read lists it (first, then the slides
	// after it, whose index moved); $d names it.
	_, res, out := applyPlan(t, deck, `{"ops": [
	  {"op": "slide.duplicate", "at": "slide2", "as": "d"},
	  {"op": "slide.set_speaker_notes", "at": "$d", "html": "<p>Hi</p>"}]}`)
	if len(res.Changed) == 0 || res.Changed[0]["slide"] != "slide5" || res.Changed[0]["speaker_notes"] != "<p>Hi</p>" || res.Changed[0]["notes"] != nil {
		t.Fatalf("changed does not show the slide's speaker_notes:\n%s", out)
	}
}

// TestSlideAliasEquations: an equation of an object on a slide a slide
// alias names is $name/s3/equation:1, in text.set's delete and in an
// html data-ref, as through the slide's address.
func TestSlideAliasEquations(t *testing.T) {
	eq := `<a14:m><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:r><m:t>E</m:t></m:r></m:oMath></m:oMathPara></a14:m>`
	box := `<p:sp xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><p:nvSpPr><p:cNvPr id="3" name="TextBox 3"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>` +
		`<p:spPr><a:xfrm><a:off x="457200" y="1371600"/><a:ext cx="2583656" cy="619337"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>` +
		`<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>x</a:t></a:r></a:p><a:p>` + eq + `<a:endParaRPr lang="en-US"/></a:p></p:txBody></p:sp>`
	src := pptxtest.Deck(t, pptxtest.Slide(pptxtest.Shape(2, "Title"), box))
	deck, res, out := applyPlan(t, src, `{"ops": [
	  {"op": "slide.duplicate", "at": "slide1", "as": "d"},
	  {"op": "text.set", "at": "$d/s3", "html": "<p>y</p>", "delete": ["$d/s3/equation:1"]}]}`)
	if res.Aliases["d"] != "slide2" || len(res.Deleted) != 0 {
		t.Fatalf("aliases %v\n%s", res.Aliases, out)
	}
	if cp := runOK(t, "read", deck, "--slide", "slide2"); strings.Contains(cp, "equation:1") || !strings.Contains(cp, "<p>y</p>") {
		t.Fatalf("the copy keeps its equation or lacks the text:\n%s", cp)
	}
	if orig := runOK(t, "read", deck, "--slide", "slide1"); !strings.Contains(orig, "slide1/s3/equation:1") {
		t.Fatalf("slide1 lost its equation:\n%s", orig)
	}
	// Sent back through the alias, the copy's equation is kept.
	_, _, out = applyPlan(t, pptxtest.Deck(t, pptxtest.Slide(pptxtest.Shape(2, "Title"), box)), `{"ops": [
	  {"op": "slide.duplicate", "at": "slide1", "as": "d"},
	  {"op": "text.set", "at": "$d/s3", "html": "<p>z</p><p><opaque data-ref=\"$d/s3/equation:1\" data-kind=\"equation\"></opaque></p>"}]}`)
	if !strings.Contains(out, `"d":"slide2"`) {
		t.Fatalf("keep through the alias:\n%s", out)
	}
}
