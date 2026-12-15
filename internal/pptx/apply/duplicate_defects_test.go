package apply

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// copiedSuffix is the end of a hazard's detail on a copy whose source
// has the same kind in the input (ruling C21).
func copiedSuffix(source string) string {
	return "; copied from " + source + ", which has it in the input"
}

// runDiagram applies plan to a fresh diagram deck and returns the
// result, failing the test on an error.
func runDiagram(t *testing.T, plan string) *Result {
	t.Helper()
	res, err := Run(testdeck.Diagram(t), []byte(plan), Options{Out: filepath.Join(t.TempDir(), "out.pptx")})
	if err != nil {
		t.Fatalf("plan %s: %v", plan, err)
	}
	return res
}

// hazardOn returns the hazard of kind on id in res, or false.
func hazardOn(res *Result, kind, id string) (Hazard, bool) {
	for _, h := range res.Hazards {
		if h.Kind == kind && h.ID == id {
			return h, true
		}
	}
	return Hazard{}, false
}

// TestDuplicateCarriesInputDefect is the pptx row of rulings C17 and
// C21: a copy carries what its source holds, defects of the input
// included. Connector slide1/s61 of the diagram deck is glued to an id
// that is not on the slide (a dangling-glue hazard in the input);
// object.duplicate of it applies, the copy keeps that glue, and the
// result reports dangling-glue on the copy's address, new (the output
// has an occurrence the input did not), its detail naming the source;
// the source's own hazard stays not new.
func TestDuplicateCarriesInputDefect(t *testing.T) {
	res := runDiagram(t, `{"ops": [{"op": "object.duplicate", "at": "slide1/s61", "as": "c"}]}`)
	cp := res.Aliases["c"]
	if cp == "" || cp == "slide1/s61" {
		t.Fatalf("aliases %v: want the copy's address", res.Aliases)
	}
	h, ok := hazardOn(res, "dangling-glue", cp)
	if !ok {
		t.Fatalf("hazards %+v: want dangling-glue on the copy %s", res.Hazards, cp)
	}
	want := "end glued to id 999, which is not on the slide" + copiedSuffix("slide1/s61")
	if !h.New || h.Detail != want {
		t.Errorf("copy's hazard %+v: want new true, detail %q", h, want)
	}
	src, ok := hazardOn(res, "dangling-glue", "slide1/s61")
	if !ok || src.New || strings.Contains(src.Detail, "copied from") {
		t.Errorf("source's hazard %+v (found %v): want new false, its own detail", src, ok)
	}
}

// TestDuplicateCopyHazardRows are the other pptx rows of ruling C21.
func TestDuplicateCopyHazardRows(t *testing.T) {
	t.Run("clean source, copy made faulty by another op", func(t *testing.T) {
		// s21 is inside group s20 and within its frame; the copy moved
		// 300 pt left leaves the frame: a group-frame the input never had
		// on s21, so no source is named.
		res := runDiagram(t, `{"ops": [
			{"op": "object.duplicate", "at": "slide1/s21", "as": "c"},
			{"op": "object.move", "at": "$c", "dx": -300}]}`)
		cp := res.Aliases["c"]
		h, ok := hazardOn(res, "group-frame", cp)
		if !ok {
			t.Fatalf("hazards %+v: want group-frame on the copy %s", res.Hazards, cp)
		}
		if !h.New || strings.Contains(h.Detail, "copied from") {
			t.Errorf("hazard %+v: want new true, no source", h)
		}
	})
	t.Run("copy of a copy names the input's unit", func(t *testing.T) {
		res := runDiagram(t, `{"ops": [
			{"op": "object.duplicate", "at": "slide1/s61", "as": "c"},
			{"op": "object.duplicate", "at": "$c", "as": "d"}]}`)
		for _, a := range []string{"c", "d"} {
			h, ok := hazardOn(res, "dangling-glue", res.Aliases[a])
			if !ok || !h.New || !strings.HasSuffix(h.Detail, copiedSuffix("slide1/s61")) {
				t.Errorf("%s (%s): hazard %+v (found %v): want new true naming slide1/s61", a, res.Aliases[a], h, ok)
			}
		}
	})
	t.Run("a group's copy names each inner source", func(t *testing.T) {
		// s24, inside group s20, is outside the group's frame in the
		// input; the copy of the group holds a copy of s24.
		res := runDiagram(t, `{"ops": [{"op": "object.duplicate", "at": "slide1/s20", "as": "g"}]}`)
		var found int
		for _, h := range res.Hazards {
			if h.Kind != "group-frame" || h.ID == "slide1/s24" {
				continue
			}
			found++
			if !h.New || !strings.HasSuffix(h.Detail, copiedSuffix("slide1/s24")) {
				t.Errorf("hazard %+v: want new true naming slide1/s24", h)
			}
		}
		if found != 1 {
			t.Errorf("hazards %+v: want one group-frame on the copy of s24", res.Hazards)
		}
	})
	t.Run("duplicate then delete leaves no hazard", func(t *testing.T) {
		res := runDiagram(t, `{"ops": [
			{"op": "object.duplicate", "at": "slide1/s61", "as": "c"},
			{"op": "object.delete", "at": "$c"}]}`)
		for _, h := range res.Hazards {
			if h.New || strings.Contains(h.Detail, "copied from") {
				t.Errorf("hazard %+v: want none new after the copy is deleted", h)
			}
		}
	})
	t.Run("slide.duplicate names the source slide's object", func(t *testing.T) {
		res := runDiagram(t, `{"ops": [{"op": "slide.duplicate", "at": "slide1"}]}`)
		want := map[string]string{"group-frame": "s24", "stale-connector": "s60", "dangling-glue": "s61"}
		var found int
		for _, h := range res.Hazards {
			if !strings.HasPrefix(h.ID, "slide2/") {
				continue
			}
			found++
			id := want[h.Kind]
			if h.ID != "slide2/"+id || !h.New || !strings.HasSuffix(h.Detail, copiedSuffix("slide1/"+id)) {
				t.Errorf("hazard %+v: want new true on slide2/%s naming slide1/%s", h, id, id)
			}
		}
		if found != len(want) {
			t.Errorf("hazards %+v: want %d on slide2", res.Hazards, len(want))
		}
	})
	t.Run("a copy of the copied slide names the input slide", func(t *testing.T) {
		res := runDiagram(t, `{"ops": [
			{"op": "slide.duplicate", "at": "slide1"},
			{"op": "slide.duplicate", "at": "slide2"},
			{"op": "object.duplicate", "at": "slide3/s61", "as": "c"}]}`)
		for _, id := range []string{"slide2/s61", "slide3/s61", res.Aliases["c"]} {
			h, ok := hazardOn(res, "dangling-glue", id)
			if !ok || !h.New || !strings.HasSuffix(h.Detail, copiedSuffix("slide1/s61")) {
				t.Errorf("%s: hazard %+v (found %v): want new true naming slide1/s61", id, h, ok)
			}
		}
	})
	t.Run("a slide copy of an object's copy names the input object", func(t *testing.T) {
		// slide1/s1000 is a copy of s61 when slide1 is copied, so
		// slide2/s1000 is a copy of a copy.
		res := runDiagram(t, `{"ops": [
			{"op": "object.duplicate", "at": "slide1/s61", "as": "c"},
			{"op": "slide.duplicate", "at": "slide1"}]}`)
		id := "slide2/" + strings.TrimPrefix(res.Aliases["c"], "slide1/")
		h, ok := hazardOn(res, "dangling-glue", id)
		if !ok || !h.New || !strings.HasSuffix(h.Detail, copiedSuffix("slide1/s61")) {
			t.Errorf("%s: hazard %+v (found %v): want new true naming slide1/s61", id, h, ok)
		}
	})
	t.Run("a fresh object on a copied slide names no source", func(t *testing.T) {
		// slide1/s1000 is a copy of s61 and slide2/s1000 a fresh
		// connector with the same id, glued to a missing id: its
		// dangling-glue is the plan's own, not slide1/s1000's.
		res := runDiagram(t, `{"ops": [
			{"op": "slide.duplicate", "at": "slide1"},
			{"op": "object.duplicate", "at": "slide1/s61", "as": "c"},
			{"op": "object.add", "at": "slide2", "kind": "connector", "geom": "straightConnector1", "name": "Fresh", "as": "f",
			 "from": [10, 10], "to": [20, 20], "to_glue": "s61:0"},
			{"op": "object.delete", "at": "slide2/s61"}]}`)
		if res.Aliases["c"] != "slide1/s1000" || res.Aliases["f"] != "slide2/s1000" {
			t.Fatalf("aliases %v: want slide1/s1000 and slide2/s1000", res.Aliases)
		}
		h, ok := hazardOn(res, "dangling-glue", "slide2/s1000")
		if !ok || !h.New || strings.Contains(h.Detail, "copied from") {
			t.Errorf("hazard %+v (found %v): want new true, no source on a fresh object", h, ok)
		}
	})
	t.Run("slide copy whose source a later op deleted", func(t *testing.T) {
		res := runDiagram(t, `{"ops": [
			{"op": "slide.duplicate", "at": "slide1"},
			{"op": "slide.delete", "at": "slide1"}]}`)
		h, ok := hazardOn(res, "dangling-glue", "slide2/s61")
		if !ok || !h.New || !strings.HasSuffix(h.Detail, copiedSuffix("slide1/s61")) {
			t.Errorf("hazard %+v (found %v): want new true naming slide1/s61", h, ok)
		}
	})
}
