package model

import (
	"strconv"
	"strings"
	"testing"
)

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

// TestHpsMeasure: a font size is the length it stores, in twips: half
// points (ten twips each) or a universal measure read to the twip,
// whole half points or not ("11.3pt", ruling B2); a negative one, or
// one in no form, is not one. HalfPoints says which a plan may newly
// write.
func TestHpsMeasure(t *testing.T) {
	for in, want := range map[string]int64{
		"22": 220, "20pt": 400, "10.5pt": 210, "0.25in": 360, "1pc": 240, "1pi": 240, "+3": 30, "24.0": 240,
		"11.3pt": 226, "1cm": 567, "1mm": 57,
	} {
		if got, ok := HpsMeasure(in); !ok || got != want {
			t.Errorf("%q = %d %v, want %d", in, got, ok, want)
		}
	}
	for _, in := range []string{"", "-2", "-1pt", "abc", "21.5", "1e2", "inf"} {
		if got, ok := HpsMeasure(in); ok {
			t.Errorf("%q = %d, want no size", in, got)
		}
	}
	for twips, want := range map[int64]bool{0: true, 210: true, 226: false, 567: false, 400: true} {
		if h, ok := HalfPoints(twips); ok != want || ok && h*TwipsPerHalfPoint != twips {
			t.Errorf("HalfPoints(%d) = %d %v, want %v", twips, h, ok, want)
		}
	}
}

// TestTableWidth: a dxa width is a twips measure, a pct width fiftieths
// or a percentage, auto and nil any form; a form its type does not take
// is no width.
func TestTableWidth(t *testing.T) {
	for _, c := range []struct {
		w, typ string
		want   Width
	}{
		{"1440", "dxa", Width{Type: "dxa", Twips: 1440}}, {"5.40pt", "dxa", Width{Type: "dxa", Twips: 108}},
		{"1in", "dxa", Width{Type: "dxa", Twips: 1440}}, {"108.0", "dxa", Width{Type: "dxa", Twips: 108}},
		{"2500", "pct", Width{Type: "pct", Percent: 50}}, {"50%", "pct", Width{Type: "pct", Percent: 50}},
		{"12.5%", "pct", Width{Type: "pct", Percent: 12.5}}, {"9%", "pct", Width{Type: "pct", Percent: 9}},
		{"0", "auto", Width{Type: "auto"}}, {"0pt", "nil", Width{Type: "nil"}}, {"50%", "auto", Width{Type: "auto"}},
	} {
		if got, ok := TableWidth(c.w, true, c.typ); !ok || got != c.want {
			t.Errorf("%q %s = %+v %v, want %+v", c.w, c.typ, got, ok, c.want)
		}
	}
	for _, c := range [][2]string{{"50%", "dxa"}, {"12pt", "pct"}, {"abc", "dxa"}, {"1e3", "dxa"}, {"100", ""}, {"100", "px"}, {"2500.5", "pct"}} {
		if got, ok := TableWidth(c[0], true, c[1]); ok {
			t.Errorf("%q %s = %+v, want no width", c[0], c[1], got)
		}
	}
	if _, ok := TableWidth("", false, "auto"); ok {
		t.Error("a width with no w:w reads")
	}
}

// TestFormatMeasures: a value that already reads as the one asked is
// kept as stored; a changed one is written in the form held (a
// universal measure in points, twips, a percentage, fiftieths), or with
// none in the class's form (Strict: points and percentages).
func TestFormatMeasures(t *testing.T) {
	for _, c := range []struct {
		cur          string
		has, strict  bool
		v            int64
		twips, halfs string
	}{
		{"0.25in", true, false, 360, "0.25in", "180pt"}, {"18pt", true, true, 360, "18pt", "180pt"},
		{"18pt", true, false, 120, "6pt", "60pt"}, {"360", true, true, 120, "120", "120"},
		{"", false, false, 130, "130", "130"}, {"", false, true, 130, "6.50pt", "65pt"},
		{"1cm", true, false, -283, "-14.15pt", "-141.50pt"}, {"abc", true, true, 20, "20", "20"},
	} {
		if got := FormatTwips(c.cur, c.has, c.strict, c.v); got != c.twips {
			t.Errorf("FormatTwips(%q, %v, %v, %d) = %q, want %q", c.cur, c.has, c.strict, c.v, got, c.twips)
		}
		if got := FormatHalfPoints(c.cur, c.has, c.strict, c.v); got != c.halfs && c.v >= 0 {
			t.Errorf("FormatHalfPoints(%q, %v, %v, %d) = %q, want %q", c.cur, c.has, c.strict, c.v, got, c.halfs)
		}
	}
	if got := FormatHalfPoints("20pt", true, false, 40); got != "20pt" {
		t.Errorf("FormatHalfPoints kept %q, want 20pt", got)
	}
	for _, c := range []struct {
		cur         string
		has, strict bool
		p           float64
		want        string
	}{
		{"2500", true, true, 50, "2500"}, {"50%", true, false, 50, "50%"}, {"2500", true, false, 25, "1250"},
		{"50%", true, false, 25, "25%"}, {"", false, false, 80, "4000"}, {"", false, true, 80, "80%"}, {"12pt", true, false, 33.3, "1665"},
	} {
		if got := FormatPercent(c.cur, c.has, c.strict, c.p); got != c.want {
			t.Errorf("FormatPercent(%q, %v, %v, %v) = %q, want %q", c.cur, c.has, c.strict, c.p, got, c.want)
		}
	}
}

// TestPointsMeasureRoundTrip: every length written as a universal
// measure reads back as itself, and a stored form that reads as v is
// what FormatTwips writes for v (property: write after read is a
// no-op).
func TestPointsMeasureRoundTrip(t *testing.T) {
	for _, v := range []int64{0, 1, 19, 20, 21, 108, 259, 1417, -1, -20, -283, 1 << 40, -(1 << 40), 2000000, -2000000} {
		s := PointsMeasure(v)
		if got, ok := TwipsMeasure(s); !ok || got != v {
			t.Errorf("PointsMeasure(%d) = %q, reads %d %v", v, s, got, ok)
		}
		if !strings.HasSuffix(s, "pt") || IsUniversalMeasure(strconv.FormatInt(v, 10)) {
			t.Errorf("PointsMeasure(%d) = %q", v, s)
		}
	}
	for _, s := range []string{"1in", "2.54cm", "25.4mm", "72pt", "6pc", "6pi", "1440", "0.3mm", "-14.15pt", "108.0"} {
		v, ok := TwipsMeasure(s)
		if !ok {
			t.Fatalf("%q does not read", s)
		}
		for _, strict := range []bool{false, true} {
			if got := FormatTwips(s, true, strict, v); got != s {
				t.Errorf("FormatTwips(%q, %v) for its own value %d = %q", s, strict, v, got)
			}
		}
	}
}
