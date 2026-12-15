package units

import "testing"

// TestSplit checks Split on the literal forms THEMEVAL defaults take in
// the corpus (0.24PT, 0DT, 0.0033333333333333DT, 15) and on texts
// that are not one literal.
func TestSplit(t *testing.T) {
	for _, tc := range []struct {
		in   string
		v    float64
		unit string
		ok   bool
	}{
		{"0.24PT", 0.24, "PT", true},
		{"0DT", 0, "DT", true},
		{"0.0033333333333333DT", 0.0033333333333333, "DT", true},
		{"15", 15, "", true},
		{".5IN", 0.5, "IN", true},
		{"1E-4", 1e-4, "", true},
		{"1E", 1, "E", true},
		{"", 0, "", false},
		{"-1", 0, "", false},
		{"1 PT", 0, "", false},
		{"1PT2", 0, "", false},
		{"PT", 0, "", false},
		{"1e999", 0, "", false},
	} {
		v, unit, ok := Split(tc.in)
		if ok != tc.ok || (ok && (v != tc.v || unit != tc.unit)) {
			t.Errorf("Split(%q) = %v, %q, %v; want %v, %q, %v", tc.in, v, unit, ok, tc.v, tc.unit, tc.ok)
		}
	}
}

// TestConvert checks the unit table: exact factors, the implicit
// internal units and an unknown unit.
func TestConvert(t *testing.T) {
	for _, tc := range []struct {
		v    float64
		unit string
		want float64
		ok   bool
	}{
		{72, "PT", 1, true}, {25.4, "MM", 1, true}, {1, "FT", 12, true}, {0.5, "dt", 0.5, true}, {1, "XX", 0, false},
	} {
		got, ok := Convert(tc.v, tc.unit)
		if ok != tc.ok || got != tc.want {
			t.Errorf("Convert(%v, %s) = %v, %v; want %v, %v", tc.v, tc.unit, got, ok, tc.want, tc.ok)
		}
	}
}
