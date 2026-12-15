package text

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan/xmlchartest"
)

// TestXMLCharRows: text.set's HTML text, field text and attribute
// values refuse exactly the shared rows' characters XML cannot store.
func TestXMLCharRows(t *testing.T) {
	for _, row := range xmlchartest.Rows() {
		if err := checkStorable(xmlchartest.Text(row.R)); (err == nil) != row.OK {
			t.Errorf("checkStorable %U: %v, want stored %v", row.R, err, row.OK)
		}
	}
}
