package cli

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan/xmlchartest"
)

// TestXMLCharRows: CharFault, and so every field tagged chars:"xml",
// refuses exactly the shared rows' characters XML cannot store.
func TestXMLCharRows(t *testing.T) {
	for _, row := range xmlchartest.Rows() {
		if msg := CharFault("name", xmlchartest.Text(row.R)); (msg == "") != row.OK {
			t.Errorf("CharFault %U: %q, want stored %v", row.R, msg, row.OK)
		}
	}
}
