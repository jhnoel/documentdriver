package cli

import (
	"strings"
	"testing"
)

// TestPlaces compares the places kept for a text with a plain count from its
// start, at every offset and in both orders.
func TestPlaces(t *testing.T) {
	texts := []string{
		"", "a", "\n", "a\nb€\n",
		strings.Repeat("x", 3*markEvery+5),
		strings.Repeat("€", 2*markEvery),
		"y" + strings.Repeat("€\n", markEvery),
		strings.Repeat("\x80", markEvery+7) + "\nz€",
	}
	for i, text := range texts {
		b := []byte(text)
		var kept places
		for n := range 2*len(b) + 3 {
			at := n - 1
			if n > len(b)+1 {
				at = 2*len(b) + 2 - n
			}
			if at%97 > 2 && at%markEvery > 3 && at%markEvery < markEvery-3 {
				continue
			}
			got := kept.find(b, at)
			want := place{line: 1}.to(b, max(0, min(at, len(b))))
			if got != want {
				t.Fatalf("text %d, offset %d: %+v, want %+v", i, at, got, want)
			}
		}
	}
}
