package edit

import (
	"strings"
	"testing"
)

// TestStoryCost: a copy costs its bytes and 256 for each tag.
func TestStoryCost(t *testing.T) {
	for data, want := range map[string]int{
		"":                               0,
		"text":                           4,
		"<w:p/>":                         6 + 256,
		strings.Repeat("<w:p></w:p>", 9): 9 * (11 + 512),
	} {
		if got := storyCost([]byte(data)); got != want {
			t.Errorf("storyCost(%q) = %d, want %d", data, got, want)
		}
	}
}
