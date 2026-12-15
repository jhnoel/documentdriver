package model

import "testing"

// TestTwipsMeasure: integers are twips; universal measures are rounded
// to the twip; anything else is not a measure.
func TestTwipsMeasure(t *testing.T) {
	for in, want := range map[string]int64{
		"1440": 1440, "-720": -720, "+5": 5, "1in": 1440, "-1in": -1440, "28.35pt": 567, "1cm": 567,
		"10mm": 567, "1pc": 240, "2pi": 480, "1.5pt": 30, "0.3mm": 17,
	} {
		if got, ok := TwipsMeasure(in); !ok || got != want {
			t.Errorf("%q = %d %v, want %d", in, got, ok, want)
		}
	}
	for _, in := range []string{"", "pt", "1.pt", ".5pt", "1e3pt", "1 pt", "1PT", "1px", "abc", "1.5", "99999999999999999999in"} {
		if got, ok := TwipsMeasure(in); ok {
			t.Errorf("%q = %d, want no measure", in, got)
		}
	}
}
