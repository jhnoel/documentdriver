package formula

import (
	"cmp"
	"slices"
	"strings"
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
		got := References(c.f)
		for i := range got {
			got[i].start, got[i].end = 0, 0
		}
		if !slices.Equal(got, c.want) {
			t.Errorf("References(%q) = %+v, want %+v", c.f, got, c.want)
		}
	}
}

// TestMapPages checks that only the page's name changes in each form of
// reference, quoted when it has to be.
func TestMapPages(t *testing.T) {
	for _, c := range []struct{ f, name, want string }{
		{"2 * Pages[Old]!Sheet.4!Width+Old!X", "New 1", "2 * Pages[New 1]!Sheet.4!Width+Old!X"},
		{"Pages[old]!X+Pages[Other]!X", "a]b", "Pages['a]b']!X+Pages[Other]!X"},
		{"Pages['Old']!X", "It's", "Pages['It''s']!X"},
		{`IF(1,GOTOPAGE( "Old" ),"Old")`, `a"b`, `IF(1,GOTOPAGE( "a""b" ),"Old")`},
		{`HYPERLINK("", "Old/Sheet.4")`, "N", `HYPERLINK("", "N/Sheet.4")`},
		{"Pages[\"]!X", `"`, `Pages['"']!X`},
		{"Sheet.4!Width", "N", ""},
	} {
		got, ok := MapPages(c.f, func(page string, link bool) (string, bool) {
			if link {
				rest, ok := strings.CutPrefix(page, "Old")
				return c.name + rest, ok
			}
			return c.name, strings.EqualFold(page, "Old") || page == `"`
		})
		if want := cmp.Or(c.want, c.f); got != want || ok != (c.want != "") {
			t.Errorf("MapPages(%q) = %q, %v, want %q", c.f, got, ok, want)
		}
	}
}

// FuzzReferences checks that no formula makes References panic, and that
// a rename of every page to its own name reads the same when no quote is
// left open.
func FuzzReferences(f *testing.F) {
	for _, s := range []string{"Pages['a''b']!Sheet.4!X", `HYPERLINK("","P")`, "'x'!A", "Pages[é]!X"} {
		f.Add(s)
	}
	f.Fuzz(func(t *testing.T, s string) {
		same, _ := MapPages(s, func(page string, _ bool) (string, bool) { return page, true })
		got, want := References(same), References(s)
		if strings.Contains(s, "'") {
			return // a stray quote before a name pairs with the ones it gets
		}
		if len(got) != len(want) {
			t.Fatalf("%q became %q", s, same)
		}
		for i := range got {
			if got[i].Page != want[i].Page || got[i].Sheet != want[i].Sheet {
				t.Fatalf("%q became %q", s, same)
			}
		}
	})
}
