package sml

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan/xmlchartest"
)

// TestXMLCharRows: EscapeX writes as _xHHHH_ exactly the shared rows'
// characters XML cannot store, and carriage return, as Excel does.
func TestXMLCharRows(t *testing.T) {
	for _, row := range xmlchartest.Rows() {
		s := xmlchartest.Text(row.R)
		escaped := EscapeX(s) != s
		if want := !row.OK || row.R == '\r'; escaped != want {
			t.Errorf("EscapeX(%U) = %q, want escaped %v", row.R, EscapeX(s), want)
		}
	}
}
