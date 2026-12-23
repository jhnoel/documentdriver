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

// TestNewSheetNameCharacters: a sheet name holds characters XML allows.
func TestNewSheetNameCharacters(t *testing.T) {
	for name, want := range map[string]bool{"a\uFFFEb": false, "a\uFFFF": false, "a\uFFFDb": true, "Größe 😀": true} {
		if got := sheetNameProblem(name) == ""; got != want {
			t.Errorf("sheetNameProblem(%q) = %q", name, sheetNameProblem(name))
		}
	}
}
