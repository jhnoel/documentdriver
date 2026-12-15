package edit

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// TestMade: Made tells what the plan made from what the input held,
// across the verbs that move an element to a new parent. Created stays
// true for an input element under a new one (its contract); Made does
// not.
func TestMade(t *testing.T) {
	w, body := open(t)
	ps := paras(body)
	inRun1, inRun2 := ps[0].Elements()[0], ps[1].Elements()[1]
	nodes, err := w.Parse(body, []byte(`<w:p><w:r><w:t>new</w:t></w:r></w:p>`), map[string]string{"w": wURI})
	if err != nil {
		t.Fatal(err)
	}
	pos, err := w.SlotEnd(body, "w:CT_Body", W("p"), true, nil, nil)
	if err != nil {
		t.Fatal(err)
	}
	if err := w.Insert(docPart, pos, nodes[0], nil); err != nil {
		t.Fatal(err)
	}
	fresh := nodes[0]
	freshRun := fresh.Elements()[0]
	// An input run moved into the new paragraph, and the new paragraph's
	// run moved into an input paragraph.
	if err := w.Move(docPart, inRun1, Into(fresh)); err != nil {
		t.Fatal(err)
	}
	if err := w.Move(docPart, freshRun, Into(ps[0])); err != nil {
		t.Fatal(err)
	}
	// An input run wrapped in a new element.
	h := w.Target(docPart, "p", []*tree.Node{ps[1]})
	wrap, err := h.Wrap(inRun2, inRun2, W("ins"), nil)
	if err != nil {
		t.Fatal(err)
	}
	for _, c := range []struct {
		name          string
		n             *tree.Node
		made, created bool
	}{
		{"input paragraph", ps[0], false, false},
		{"new paragraph", fresh, true, true},
		{"input run moved into the new paragraph", inRun1, false, true},
		{"its text", inRun1.Elements()[0], false, true},
		{"new run moved into an input paragraph", freshRun, true, false},
		{"its text", freshRun.Elements()[0], true, false},
		{"new wrapper", wrap, true, true},
		{"input run wrapped", inRun2, false, true},
	} {
		if got := w.Made(c.n); got != c.made {
			t.Errorf("%s: Made %v, want %v", c.name, got, c.made)
		}
		if got := w.Created(c.n); got != c.created {
			t.Errorf("%s: Created %v, want %v", c.name, got, c.created)
		}
	}
	// Unwrapping keeps each child's answer.
	if err := h.Unwrap(wrap); err != nil {
		t.Fatal(err)
	}
	if w.Made(inRun2) {
		t.Error("input run unwrapped: Made true, want false")
	}
}
