package formula

import "testing"

func TestReadsSheet(t *testing.T) {
	for src, want := range map[string]bool{
		"Budget!A1":            true,
		"1+'budget'!$A:$B":     true,
		"SUM(Jan:Mar!A1)":      true,
		"A1+Other!A1":          false,
		"[1]Budget!A1":         false,
		`INDIRECT("Budget!A")`: false,
		"Budget!Rate":          false,
	} {
		if got := ReadsSheet(src, "Budget"); got != want {
			t.Errorf("ReadsSheet(%q) = %v, want %v", src, got, want)
		}
	}
}
