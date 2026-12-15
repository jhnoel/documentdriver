package tree

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan/xmlchartest"
)

// TestXMLCharRows: the tokenizer, SetText and SetAttr refuse exactly
// the shared rows' characters XML cannot store.
func TestXMLCharRows(t *testing.T) {
	for _, row := range xmlchartest.Rows() {
		s := xmlchartest.Text(row.R)
		_, err := Parse([]byte("<r>" + s + "</r>"))
		if (err == nil) != row.OK {
			t.Errorf("Parse text %U: %v, want stored %v", row.R, err, row.OK)
		}
		doc, err := Parse([]byte("<r/>"))
		if err != nil {
			t.Fatal(err)
		}
		if err := doc.Root().SetText(s); (err == nil) != row.OK {
			t.Errorf("SetText %U: %v, want stored %v", row.R, err, row.OK)
		}
		if err := doc.Root().SetAttr("v", s); (err == nil) != row.OK {
			t.Errorf("SetAttr %U: %v, want stored %v", row.R, err, row.OK)
		}
	}
}
