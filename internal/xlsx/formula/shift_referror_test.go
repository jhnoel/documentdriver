package formula

import "testing"

// TestShiftAfterRefError checks that a reference whose sheet is #REF!
// stays while the others of its formula move.
func TestShiftAfterRefError(t *testing.T) {
	e := Edit{Sheet: "S", Kind: InsertRows, At: 5, Count: 1}
	for _, tc := range []struct{ src, own, want string }{
		{"#REF!$A$10:$B$20", "", "#REF!$A$10:$B$20"},
		{"#REF!A10+A10", "S", "#REF!A10+A11"},
		{"S!$A$10,#REF!$A$10", "", "S!$A$11,#REF!$A$10"},
		{"#N/A+A10", "S", "#N/A+A11"},
	} {
		got, err := Shift(tc.src, Sheets{Own: tc.own, Order: []string{"S"}}, e)
		if err != nil || got != tc.want {
			t.Errorf("%s: %q, %v; want %q", tc.src, got, err, tc.want)
		}
	}
}
