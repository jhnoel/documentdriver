package render

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan/xmlchartest"
)

// TestXMLCharRows: SVG text drops exactly the shared rows' characters
// XML cannot store, and writes tab, line feed and carriage return as a
// space.
func TestXMLCharRows(t *testing.T) {
	for _, row := range xmlchartest.Rows() {
		want := "ab"
		switch {
		case row.R == '\t' || row.R == '\n' || row.R == '\r':
			want = "a b"
		case row.OK:
			want = xmlchartest.Text(row.R)
		}
		if got := svgText(xmlchartest.Text(row.R)); got != want {
			t.Errorf("svgText(%U) = %q, want %q", row.R, got, want)
		}
	}
}
