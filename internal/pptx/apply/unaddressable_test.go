package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
)

// TestUnaddressableObjects: an object whose cNvPr id no address can
// name (empty, or holding a character the grammar uses: "/", "#", ":",
// "~") is left out of read with a slide note, as the contract's degraded
// read leaves out what it cannot model, so read never shows an address
// every operation refuses; the other objects read and edit as before
// (hunt3 #7).
func TestUnaddressableObjects(t *testing.T) {
	shape := func(id string) string {
		return strings.Replace(pptxtest.Shape(9, "x"), `id="9"`, `id="`+id+`"`, 1)
	}
	slide := pptxtest.Slide(pptxtest.Shape(2, "kept"), shape(""), shape("4~2"), shape("a/b"), shape("5"))
	path := pptxtest.Deck(t, slide)
	s, err := readSlide(path, "slide1")
	if err != nil {
		t.Fatal(err)
	}
	var ids []string
	for _, o := range s.Objects {
		ids = append(ids, o.ID)
	}
	if strings.Join(ids, " ") != "s2 s5" {
		t.Errorf("objects %v, want s2 s5", ids)
	}
	var notes []string
	for _, o := range s.Omitted {
		notes = append(notes, o.Prop+": "+o.Reason)
	}
	if len(notes) != 3 || !strings.Contains(notes[0], `cNvPr id ""`) || !strings.Contains(notes[1], `"4~2"`) {
		t.Errorf("notes %q", notes)
	}
	if _, err := Run(path, []byte(`{"ops":[{"op":"object.set","at":"slide1/s5","name":"Five"}]}`), Options{}); err != nil {
		t.Errorf("edit beside unaddressable objects: %v", err)
	}
	// model.Addressable agrees with the plan grammar: an addressable id
	// is a valid object id naming itself, not an ordinal form.
	for _, raw := range []string{"", "1", "17", "s3", "a/b", "4~2", "~", "#1", "x:y", "007", " 5", "abc"} {
		want := edit.ValidObjectID("s"+raw) && !strings.Contains(raw, "~")
		if got := model.Addressable(raw); got != want {
			t.Errorf("Addressable(%q) = %v, want %v", raw, got, want)
		}
	}
}
