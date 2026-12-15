package model

import "testing"

// FuzzMeasure feeds arbitrary attribute values to the length and
// percentage parsers read and the format operations share: they never
// panic; a value that reads is kept as stored when written back as
// itself (FormatTwips, FormatHalfPoints, FormatPercent), whatever the
// class; a font size is a length in twips; and
// a length written in points reads back as the same twips.
func FuzzMeasure(f *testing.F) {
	for _, s := range []string{"1440", "-720", "+5", "108.0", "5.40pt", "1in", "2.54cm", "25.4mm", "6pc", "6pi",
		"-14.15pt", "50%", "12.5%", "2500", "11.3pt", "1e3", "inf", "pt", "1.pt", "99999999999999999999in", "-0.0%", ""} {
		f.Add(s, "dxa")
		f.Add(s, "pct")
	}
	f.Fuzz(func(t *testing.T, s, typ string) {
		if v, ok := TwipsMeasure(s); ok {
			for _, strict := range []bool{false, true} {
				if got := FormatTwips(s, true, strict, v); got != s {
					t.Fatalf("FormatTwips(%q) for its own %d = %q", s, v, got)
				}
			}
			if v > -1<<40 && v < 1<<40 {
				if got, ok := TwipsMeasure(PointsMeasure(v)); !ok || got != v {
					t.Fatalf("PointsMeasure(%d) = %q reads %d %v", v, PointsMeasure(v), got, ok)
				}
			}
		}
		if tw, ok := HpsMeasure(s); ok {
			if tw < 0 {
				t.Fatalf("HpsMeasure(%q) = %d", s, tw)
			}
			if h, whole := HalfPoints(tw); whole && h < 1<<40 {
				if got := FormatHalfPoints(s, true, true, h); got != s {
					t.Fatalf("FormatHalfPoints(%q) for its own %d = %q", s, h, got)
				}
			}
		}
		if w, ok := TableWidth(s, true, typ); ok && w.Type == "pct" {
			if got := FormatPercent(s, true, false, w.Percent); got != s {
				t.Fatalf("FormatPercent(%q) for its own %v = %q", s, w.Percent, got)
			}
		}
	})
}
