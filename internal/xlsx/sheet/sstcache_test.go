package sheet

import (
	"fmt"
	"strings"
	"testing"
)

// TestSSTCache: a long item is decoded once however often it is asked
// for, short and long items read the same each time, and the texts held
// stay within maxCached.
func TestSSTCache(t *testing.T) {
	long := `<si><r><t>x_x0041_</t></r><rPh sb="0" eb="1">` + strings.Repeat("<t/>", 500) + `</rPh></si>`
	s, err := OpenSST(`<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><si><t>short</t></si>` + long + `</sst>`)
	if err != nil {
		t.Fatal(err)
	}
	for range 100 {
		for i, want := range []string{"short", "xA"} {
			if got, err := s.Text(i); err != nil || got != want {
				t.Fatalf("Text(%d) = %q, %v", i, got, err)
			}
		}
		if rich, err := s.Rich(1); err != nil || !rich {
			t.Fatalf("Rich(1) = %v, %v", rich, err)
		}
	}
	if limit := int64(2*len(long) + 100*len("<si><t>short</t></si>")); s.fed > limit {
		t.Errorf("%d bytes scanned, want at most %d", s.fed, limit)
	}

	var b strings.Builder
	const n = 200
	for i := range n {
		fmt.Fprintf(&b, "<si><t>%d%s</t></si>", i, strings.Repeat("y", 40_000))
	}
	s, err = OpenSST(`<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">` + b.String() + `</sst>`)
	if err != nil {
		t.Fatal(err)
	}
	for i := range n {
		if got, err := s.Text(i); err != nil || !strings.HasPrefix(got, fmt.Sprintf("%dy", i)) {
			t.Fatalf("Text(%d) = %.10q, %v", i, got, err)
		}
		if s.cache.size > maxCached {
			t.Fatalf("%d bytes held, want at most %d", s.cache.size, maxCached)
		}
	}
}
