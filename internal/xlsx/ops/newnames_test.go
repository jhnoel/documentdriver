package ops

import "testing"

// TestNewNameWords: TRUE and FALSE are logical values in a formula, so
// they are no names.
func TestNewNameWords(t *testing.T) {
	for name, want := range map[string]bool{"TRUE": false, "False": false, "true": false, "Truest": true, "R": false, "Tax": true} {
		if got := validDefinedName(name); got != want {
			t.Errorf("validDefinedName(%q) = %v", name, got)
		}
	}
}
