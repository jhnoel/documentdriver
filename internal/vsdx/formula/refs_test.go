package formula

import (
	"slices"
	"testing"
)

// TestReferences checks the page, link flag and sheet of each form of
// reference, and that text in strings gives none.
func TestReferences(t *testing.T) {
	for _, c := range []struct {
		f    string
		want []Named
	}{
		{"Width*0.5", nil},
		{"Sheet.3!Width+Box!Width", []Named{{Sheet: "Sheet.3"}, {Sheet: "Box"}}},
		{"Rectangle.12!Width", []Named{{Sheet: "Rectangle.12"}}},
		{"'My box'!Width", []Named{{Sheet: "My box"}}},
		{"Pages[Page-2]!Sheet.4!Width*2", []Named{{Page: "Page-2", Sheet: "Sheet.4"}}},
		{"pages[2]!PageWidth", []Named{{Page: "2"}}},
		{"Pages['It''s ]!']!X", []Named{{Page: "It's ]!"}}},
		{"Pages[Page 3]!Box.7!X", []Named{{Page: "Page 3", Sheet: "Box.7"}}},
		{`GOTOPAGE( "A ""b""" )`, []Named{{Page: `A "b"`}}},
		{`HYPERLINK("", "P/Sheet.4")`, []Named{{Page: "P/Sheet.4", Link: true}}},
		{`HYPERLINK("a.vsdx","P")`, nil},
		{`GOTOPAGE("A"&"B")`, nil},
		{`"Pages[Page-2]!Sheet.4!Width"`, nil},
		{"Pages[", nil},
		{"Pages['a", nil},
		{`GOTOPAGE("`, nil},
	} {
		if got := References(c.f); !slices.Equal(got, c.want) {
			t.Errorf("References(%q) = %+v, want %+v", c.f, got, c.want)
		}
	}
}

// FuzzReferences checks that no formula makes References panic.
func FuzzReferences(f *testing.F) {
	for _, s := range []string{"Pages['a''b']!Sheet.4!X", `HYPERLINK("","P")`, "'x'!A", "Pages[é]!X"} {
		f.Add(s)
	}
	f.Fuzz(func(_ *testing.T, s string) { References(s) })
}
