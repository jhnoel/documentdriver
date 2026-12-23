package opc

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// TestRelsHyperlinkTo: HyperlinkTo finds the first external hyperlink to a
// target, also one added, removed or changed after an earlier call.
func TestRelsHyperlinkTo(t *testing.T) {
	const a, b = "https://example.com/a", "https://example.com/b"
	r, err := reachPackage(t, false).Rels("/x/a.xml")
	if err != nil {
		t.Fatal(err)
	}
	add := func(relType, target string, external bool) string {
		id, err := r.Add(relType, target, external)
		if err != nil {
			t.Fatal(err)
		}
		return id
	}
	check := func(when, target, want string) {
		t.Helper()
		if got := r.HyperlinkTo(target); got != want {
			t.Errorf("%s: HyperlinkTo(%q) = %q, want %q", when, target, got, want)
		}
	}
	check("before any link", a, "")
	add(ctypes.RelImage, a, true)
	add(ctypes.RelHyperlink, a, false)
	first := add(ctypes.RelHyperlink, a, true)
	second := add(ctypes.RelHyperlink, a, true)
	check("added", a, first)
	other := add(ctypes.RelHyperlink, b, true)
	check("added after a lookup", b, other)
	r.Remove(first)
	check("removed", a, second)
	if err := r.SetTarget(second, b); err != nil {
		t.Fatal(err)
	}
	check("target changed away", a, "")
	check("target changed to it", b, second)
}
