package read

import (
	"encoding/json"
	"os"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestPageHugeCoordinate checks contract §10 on a shape whose stored
// PinX (1E+307 inches) is finite but overflows to +Inf in points: read
// --page succeeds, leaves that shape out with a note at its address,
// and shows every other object (hunt finding 5).
func TestPageHugeCoordinate(t *testing.T) {
	path := vsdxtest.Patched(t, "v5-glue", map[string][2]string{
		"visio/pages/page1.xml": {"N='PinX' V='5'", "N='PinX' V='1E+307'"},
	})
	input, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	b, err := Page(input, "sha256:x", "page0", Options{})
	if err != nil {
		t.Fatalf("Page: %v", err)
	}
	ids := pageIDs(t, b)
	if slices.Contains(ids, "page0/s2") {
		t.Errorf("objects %v include page0/s2, whose box is not finite", ids)
	}
	if !slices.Contains(ids, "page0/s1") || !slices.Contains(ids, "page0/s6") {
		t.Errorf("objects %v lack the readable shapes page0/s1 and page0/s6", ids)
	}
	var v struct {
		Notes []Note `json:"notes"`
	}
	if err := json.Unmarshal(b, &v); err != nil {
		t.Fatal(err)
	}
	if !slices.ContainsFunc(v.Notes, func(n Note) bool { return n.At == "page0/s2" }) {
		t.Errorf("notes %v have no entry at page0/s2", v.Notes)
	}
	for _, units := range []string{"pt", "in"} {
		if _, err := Page(input, "sha256:x", "page0", Options{Units: units, Detail: "full"}); err != nil {
			t.Errorf("Page units %s detail full: %v", units, err)
		}
		if _, err := Page(input, "sha256:x", "page0", Options{Units: units, Detail: "sites"}); err != nil {
			t.Errorf("Page units %s detail sites: %v", units, err)
		}
	}
}

// TestPageHugeSize checks that a page whose PageWidth overflows in
// points reads with its size left out and a note, never an io error.
func TestPageHugeSize(t *testing.T) {
	path := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/pages.xml": {"N='PageWidth' V='8.5'", "N='PageWidth' V='1E+307'"},
	})
	input, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	b, err := Page(input, "sha256:x", "page0", Options{})
	if err != nil {
		t.Fatalf("Page: %v", err)
	}
	var v struct {
		Size  []json.Number `json:"size"`
		Notes []Note        `json:"notes"`
	}
	if err := json.Unmarshal(b, &v); err != nil {
		t.Fatal(err)
	}
	if v.Size != nil {
		t.Errorf("size %v shown for a page whose width is not finite in points", v.Size)
	}
	if !slices.ContainsFunc(v.Notes, func(n Note) bool { return n.At == "page0" }) {
		t.Errorf("notes %v have no entry at page0", v.Notes)
	}
}
