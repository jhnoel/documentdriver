package apply

import (
	"strings"
	"testing"
)

// TestCreatedObjectHazards holds ruling C21 for objects the plan makes
// fresh: new is true when the output has an occurrence of the fault
// that the input did not have. In the diagram deck, connector
// slide1/s61 is glued to id 999, not on the slide (dangling-glue in the
// input); s60 is a stale connector and s24 lies outside its group's
// frame.
func TestCreatedObjectHazards(t *testing.T) {
	t.Run("a fresh object at a deleted faulty object's address", func(t *testing.T) {
		// With s61 (and its reference to 999), s70 and s71 gone, the
		// slide's highest id is 60, so the fresh connector takes id 61.
		// It is glued to s3, which is then deleted: a dangling-glue at
		// slide1/s61 again, but this occurrence is the plan's own.
		res := runDiagram(t, `{"ops": [
			{"op": "object.delete", "at": "slide1/s61"},
			{"op": "object.delete", "at": "slide1/s70"},
			{"op": "object.delete", "at": "slide1/s71"},
			{"op": "object.add", "at": "slide1", "kind": "connector", "geom": "straightConnector1", "name": "Fresh", "as": "f",
			 "from": [10, 10], "to": [20, 20], "to_glue": "s3:0"},
			{"op": "object.delete", "at": "slide1/s3"}]}`)
		if res.Aliases["f"] != "slide1/s61" {
			t.Fatalf("aliases %v: want the fresh connector at slide1/s61", res.Aliases)
		}
		h, ok := hazardOn(res, "dangling-glue", "slide1/s61")
		if !ok || !h.New || strings.Contains(h.Detail, "copied from") || strings.Contains(h.Detail, "999") {
			t.Errorf("hazard %+v (found %v): want new true, the fresh connector's own detail", h, ok)
		}
		if s, ok := hazardOn(res, "stale-connector", "slide1/s60"); !ok || s.New {
			t.Errorf("untouched s60: hazard %+v (found %v): want new false", s, ok)
		}
	})
	t.Run("grouped input objects keep their faults", func(t *testing.T) {
		// group.create makes the group fresh, not the objects moved
		// into it: their faults are the input's.
		res := runDiagram(t, `{"ops": [{"op": "group.create", "at": ["slide1/s60", "slide1/s61"], "name": "G"}]}`)
		for _, k := range [][2]string{{"stale-connector", "slide1/s60"}, {"dangling-glue", "slide1/s61"}} {
			h, ok := hazardOn(res, k[0], k[1])
			if !ok || h.New {
				t.Errorf("%s on %s: hazard %+v (found %v): want new false", k[0], k[1], h, ok)
			}
		}
	})
	t.Run("an input object moved out of its group's frame", func(t *testing.T) {
		res := runDiagram(t, `{"ops": [{"op": "object.move", "at": "slide1/s21", "dx": -300}]}`)
		if h, ok := hazardOn(res, "group-frame", "slide1/s21"); !ok || !h.New {
			t.Errorf("moved s21: hazard %+v (found %v): want new true", h, ok)
		}
		if h, ok := hazardOn(res, "group-frame", "slide1/s24"); ok && h.New {
			t.Errorf("s24: hazard %+v: want new false", h)
		}
	})
}
