package edit

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// TestPlaceUnlisted checks that elements the schema table does not list
// go after the listed ones in the order they are placed, and before the
// record that ends the content.
func TestPlaceUnlisted(t *testing.T) {
	for _, tc := range []struct{ name, have, want string }{
		{"empty", ``, `<x:a/><x:b/>`},
		{"after listed", `<w:b/>`, `<w:b/><x:a/><x:b/>`},
		{"before the record", `<w:b/><w:rPrChange/>`, `<w:b/><x:a/><x:b/><w:rPrChange/>`},
		{"record alone", `<w:rPrChange/>`, `<x:a/><x:b/><w:rPrChange/>`},
	} {
		t.Run(tc.name, func(t *testing.T) {
			w, h, p := para(t, 0)
			parse := func(xml string) []*tree.Node {
				t.Helper()
				ns, err := w.Parse(p, []byte(xml), map[string]string{"x": "urn:x"})
				if err != nil {
					t.Fatal(err)
				}
				return ns
			}
			ppr, err := h.EnsureIn(p, W("pPr"))
			if err != nil {
				t.Fatal(err)
			}
			for _, n := range parse(tc.have) {
				if err := ppr.AppendChild(n); err != nil {
					t.Fatal(err)
				}
			}
			for _, n := range parse(`<x:a/><x:b/>`) {
				if err := h.PlaceUnlisted(ppr, n, W("rPrChange")); err != nil {
					t.Fatal(err)
				}
			}
			var got strings.Builder
			for c := range ppr.ElementsSeq() {
				got.WriteString("<" + c.Name() + "/>")
			}
			if got.String() != tc.want {
				t.Errorf("got %s, want %s", got.String(), tc.want)
			}
		})
	}
}
