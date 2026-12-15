package math

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan/xmlchartest"
)

// TestXMLCharRows: an equation refuses exactly the shared rows'
// characters XML cannot store (other grammar errors aside).
func TestXMLCharRows(t *testing.T) {
	for _, row := range xmlchartest.Rows() {
		_, err := parseEquation(xmlchartest.Text(row.R), false)
		if got := err != nil && strings.Contains(err.Error(), "cannot appear in an equation"); got == row.OK {
			t.Errorf("parseEquation %U: %v, want stored %v", row.R, err, row.OK)
		}
	}
}
