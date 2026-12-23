package edit

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestHyperlinkReuse: a target has one relationship, until Prune removes
// it.
func TestHyperlinkReuse(t *testing.T) {
	w := workspace(t, testdeck.Diagram(t))
	link := func(r *PartRels, target string) string {
		id, err := r.Hyperlink(target)
		if err != nil {
			t.Fatal(err)
		}
		if got, external, ok := r.Link(id); !ok || !external || got != target {
			t.Fatalf("%s is to %q", id, got)
		}
		return id
	}
	r := target(t, w, "slide1#10").Rels()
	a, b := link(r, "https://a.example/"), link(r, "https://b.example/")
	if a == b || link(r, "https://a.example/") != a || link(r, "https://b.example/") != b {
		t.Fatalf("ids %s and %s are not kept", a, b)
	}
	if other := link(target(t, w, "slide1#11").Rels(), "https://b.example/"); other != b {
		t.Errorf("another object's link is %s, want %s", other, b)
	}
	if err := r.Prune([]string{a}); err != nil {
		t.Fatal(err)
	}
	if _, _, ok := r.Link(a); ok {
		t.Fatalf("%s is still there", a)
	}
	link(r, "https://a.example/")
	if link(r, "https://b.example/") != b {
		t.Error("the link kept has another id")
	}
}
