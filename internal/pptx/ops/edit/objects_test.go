package edit

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestHoldObjects looks every object of a slide with groups, repeated ids
// and mc:AlternateContent up with the list held and without.
func TestHoldObjects(t *testing.T) {
	w := workspace(t, testdeck.Diagram(t))
	l, err := w.listObjects(slide1)
	if err != nil {
		t.Fatal(err)
	}
	var visited []*tree.Node
	walkProjected(spTreeOf(t, w), func(e *tree.Node) bool { visited = append(visited, e); return true })
	if len(l.nodes) != len(visited) {
		t.Fatalf("%d objects listed, want %d", len(l.nodes), len(visited))
	}
	for ref, e := range l.nodes {
		if got, err := w.find(ref.part, ref.id, ref.ord); err != nil || got != e {
			t.Errorf("%s: found another object (%v)", ref, err)
		}
	}
	missing := func() string { _, err := w.ResolveIn(slide1, "s4000~2"); return err.Error() }
	g, err := w.Resolve("slide1#20")
	if err != nil {
		t.Fatal(err)
	}
	kids, err := w.Children(g)
	if err != nil {
		t.Fatal(err)
	}
	want := missing()
	release := w.HoldObjects(slide1)
	if got := missing(); got != want {
		t.Errorf("held: %s, want %s", got, want)
	}
	if held, err := w.Children(g); err != nil || !slices.Equal(held, kids) || len(kids) == 0 {
		t.Errorf("held: children %v (%v), want %v", held, err, kids)
	}
	release()
	if err := w.RemoveObject(kids[0]); err != nil {
		t.Fatal(err)
	}
	if _, err := w.Kind(kids[0]); err == nil {
		t.Error("a removed object is still found")
	}
}
