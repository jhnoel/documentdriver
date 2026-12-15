package text

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/htmlx"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan/xmlchartest"
)

// TestXMLCharRows: text.set's HTML check (text and attribute values),
// text.replace's with and the read view refuse, or show as U+FFFD,
// exactly the shared rows' characters XML cannot store.
func TestXMLCharRows(t *testing.T) {
	doc, err := tree.Parse([]byte(`<p:txBody xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:p><a:r><a:t>x</a:t></a:r></a:p></p:txBody>`))
	if err != nil {
		t.Fatal(err)
	}
	const fault = "cannot be stored in XML"
	for _, row := range xmlchartest.Rows() {
		s := xmlchartest.Text(row.R)
		err := checkDOM(&htmlx.Node{Kids: []*htmlx.Node{{Text: s}}})
		if got := err != nil && strings.Contains(err.Error(), fault); got == row.OK {
			t.Errorf("HTML text %U: %v, want stored %v", row.R, err, row.OK)
		}
		err = checkDOM(&htmlx.Node{Kids: []*htmlx.Node{{Tag: "span", Attrs: []htmlx.Attr{{Name: "style", Value: s}}}}})
		if got := err != nil && strings.Contains(err.Error(), fault); got == row.OK {
			t.Errorf("HTML attribute %U: %v, want stored %v", row.R, err, row.OK)
		}
		_, _, err = Replace(doc.Root(), "x", s, false, 0)
		if got := err != nil && strings.Contains(err.Error(), fault); got == row.OK {
			t.Errorf("Replace with %U: %v, want stored %v", row.R, err, row.OK)
		}
		if got := shownText(s) == s; got != row.OK {
			t.Errorf("shownText(%U) = %q, want shown as it is: %v", row.R, shownText(s), row.OK)
		}
		if got := xmlText(s) == s; got != row.OK {
			t.Errorf("xmlText(%U) = %q, want shown as it is: %v", row.R, xmlText(s), row.OK)
		}
	}
}
