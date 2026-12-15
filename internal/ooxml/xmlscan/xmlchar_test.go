package xmlscan_test

import (
	"testing"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan/xmlchartest"
)

// TestXMLCharRows: IsXMLChar and InvalidCharAt keep the shared rows'
// set, the one every caller is tested on.
func TestXMLCharRows(t *testing.T) {
	for _, row := range xmlchartest.Rows() {
		if got := xmlscan.IsXMLChar(row.R); got != row.OK {
			t.Errorf("IsXMLChar(%U) = %v, want %v", row.R, got, row.OK)
		}
		want := -1
		if !row.OK {
			want = 1
		}
		if got := xmlscan.InvalidCharAt(xmlchartest.Text(row.R)); got != want {
			t.Errorf("InvalidCharAt(%q) = %d, want %d", xmlchartest.Text(row.R), got, want)
		}
	}
}

// TestInvalidCharAtIsIsXMLChar: InvalidCharAt's ASCII fast path and its
// decode agree with IsXMLChar on every rune UTF-8 can encode, so the
// class has one definition.
func TestInvalidCharAtIsIsXMLChar(t *testing.T) {
	for r := rune(0); r <= utf8.MaxRune; r++ {
		if !utf8.ValidRune(r) {
			continue
		}
		if got, want := xmlscan.InvalidCharAt(string(r)) < 0, xmlscan.IsXMLChar(r); got != want {
			t.Fatalf("InvalidCharAt(%U) stores it: %v, IsXMLChar: %v", r, got, want)
		}
	}
}
