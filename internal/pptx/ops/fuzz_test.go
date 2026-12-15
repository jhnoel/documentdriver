package ops

import (
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// FuzzPlan decodes and compiles arbitrary plan JSON and, when it
// compiles, runs it against the minimal deck and against a deck whose
// slide holds the merged table fixture (pptxtest.MergedTableSlide: a
// shape s2, a table s3), and snapshots each result (the write-set check
// and the well-formedness re-check). Any step may refuse; none may
// panic or hang. The decks are never committed.
func FuzzPlan(f *testing.F) {
	for _, s := range []string{
		`{"ops": [{"op": "object.set", "at": "slide1/s2", "box": [72, 120, 180, 54], "rot": 30}]}`,
		`{"ops": [{"op": "object.move", "at": "slide1/s3", "dx": 10, "dy": -5}]}`,
		`{"ops": [{"op": "object.add", "at": "slide1", "as": "c", "name": "Cache", "kind": "shape", "geom": "rect", "box": [300, 200, 90, 60], "fill": {"scheme": "accent2"}, "html": "<b>Cache</b>"}]}`,
		`{"units": "emu", "ops": [{"op": "object.add", "at": "slide1", "name": "", "kind": "shape", "box": [0, 0, 914400, 914400], "path": "M0 0 L10 10 Q20 0 30 10 Z"}]}`,
		`{"ops": [{"op": "text.set", "at": "slide1/s2", "html": "<p>a</p><ul><li data-char=\"-\">b</li></ul>"}]}`,
		`{"ops": [{"op": "text.replace", "at": "slide1/s3", "select": "Database", "with": "Store", "all": true}]}`,
		`{"ops": [{"op": "group.create", "as": "g", "name": "G", "at": ["slide1/s2", "slide1/s3"]}, {"op": "group.ungroup", "at": "$g"}]}`,
		`{"ops": [{"op": "object.duplicate", "at": "slide1/s2", "as": "d"}, {"op": "object.reorder", "at": "$d", "to": "back"}, {"op": "object.delete", "at": "slide1/s5"}]}`,
		`{"ops": [{"op": "object.set", "at": "slide1/s4", "line": {"w": 2, "dash": "dash", "tail": "triangle"}}]}`,
		`{"ops": [{"op": "slide.duplicate"}, {"op": "slide.add"}]}`,
		`{"ops": [{"op": "slide.duplicate", "at": "slide1"}, {"op": "slide.duplicate", "at": "slide2", "to": "slide1", "position": "before"}, {"op": "object.set", "at": "slide2/s2", "name": "x"}]}`,
		`{"ops": [{"op": "slide.add", "layout": "slideLayout1"}, {"op": "slide.add", "layout": "slideLayout1", "to": "slide1", "position": "after"}, {"op": "text.set", "at": "slide3/s2", "html": "x"}]}`,
		`{"ops": [{"op": "slide.set_speaker_notes", "at": "slide1", "html": "<p>Notes <b>here</b></p>"}, {"op": "slide.set_speaker_notes", "at": "slide1", "html": ""}]}`,
		`{"ops": [{"op": "document.set_properties", "title": "T <&>", "content_status": ""}, {"op": "document.set_properties", "title": "T <&>"}, {"op": "document.set_properties"}]}`,
		`{"ops": [{"op": "row.insert", "at": "slide1/s3/row:2", "position": "after", "count": 2}, {"op": "row.delete", "at": "slide1/s3/row:3"}, {"op": "text.set", "at": "slide1/s3/row:3/cell:1", "html": "x"}]}`,
		`{"ops": [{"op": "column.insert", "at": "slide1/s3/column:1", "position": "before"}, {"op": "column.delete", "at": "slide1/s3/column:3", "count": 2}, {"op": "row.delete", "at": "slide1/s3/row:2"}]}`,
		`{"ops": [{"op": "row.insert", "at": "slide1/s2/row:1"}, {"op": "column.insert", "at": "slide1/s3/column:0", "position": "after", "count": 1001}, {"op": "row.delete", "at": "slide1/s3/row:1/cell:1"}]}`,
		// Hunt finding 10: values refused with the plan, or (rot) taken
		// modulo 360.
		`{"ops": [{"op": "object.set", "at": "slide1/s2", "rot": -90}, {"op": "object.set", "at": "slide1/s3", "rot": 450}]}`,
		`{"ops": [{"op": "object.move", "at": "slide1/s2", "dx": 1e20}, {"op": "object.duplicate", "at": "slide1/s3", "dy": -1e20}]}`,
		`{"units": "emu", "ops": [{"op": "object.move", "at": "slide1/s2", "dx": 0.5}]}`,
		`{"ops": [{"op": "text.replace", "at": "slide1/s2", "select": "a", "with": "a\u0000b"}]}`,
		`{"ops": [{"op": "object.duplicate", "at": "slide1/s2", "as": "a"}, {"op": "object.duplicate", "at": "slide1/s3", "as": "a"}]}`,
		`{"ops": [{"op": "object.set", "at": "slide1/s2", "name": "a\u0007", "path": "M0 0 L1e20 1e20 Z"}]}`,
		`{"ops": [{"op": "text.set", "at": "slide1/s2", "html": "<ul><li data-char=\"-\" data-bu-size=\"46.985%\">a</li></ul>"}]}`,
	} {
		f.Add(s)
	}
	dir := f.TempDir()
	var decks []string
	for i, from := range []string{testdeck.Minimal(f), pptxtest.Deck(f, pptxtest.MergedTableSlide())} {
		src, err := os.ReadFile(from) //nolint:gosec // G304: a test deck
		if err != nil {
			f.Fatal(err)
		}
		deck := filepath.Join(dir, "deck"+strconv.Itoa(i)+".pptx")
		if err := os.WriteFile(deck, src, 0o644); err != nil { //nolint:gosec // G306: a test deck
			f.Fatal(err)
		}
		decks = append(decks, deck)
	}
	snap := filepath.Join(dir, "snap.pptx")
	f.Fuzz(func(t *testing.T, s string) {
		plan, err := DecodePlan(strings.NewReader(s))
		if err != nil {
			return
		}
		steps, err := plan.Compile()
		if err != nil {
			return
		}
		for _, deck := range decks {
			fuzzRun(t, deck, snap, steps)
		}
	})
}

// fuzzRun runs compiled steps against deck and snapshots the result to
// snap; a refusal at any step ends the run.
func fuzzRun(t *testing.T, deck, snap string, steps []Op) {
	tx, err := Begin(deck)
	if err != nil {
		t.Fatal(err)
	}
	defer tx.Rollback()
	for _, op := range steps {
		if err := tx.Run(op); err != nil {
			return
		}
	}
	os.Remove(snap)
	if err := tx.Snapshot(snap); err != nil {
		return
	}
}
