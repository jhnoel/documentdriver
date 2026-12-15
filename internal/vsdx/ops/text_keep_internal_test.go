package ops

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// TestKeepRawTextDecodes is the property of keepRawText: whatever the
// stored bytes and the new text, the result decodes to the new text;
// and where the change lies away from a reference or CR LF, the
// stored bytes around it are kept (the result holds them).
func TestKeepRawTextDecodes(t *testing.T) {
	raws := []string{
		"Shape A\r\n", "a &amp; b\r\nc", "x&#13;y", "&lt;&gt;&#x20AC;\r\n\r\n", "\r\n", "é&#233;é", "plain",
	}
	edits := []func(string) string{
		func(s string) string { return "Q" + s },
		func(s string) string { return s + "Q" },
		func(s string) string { return strings.Replace(s, "a", "QQZ", 1) },
		func(s string) string { return strings.Replace(s, "\n", "", 1) },
		func(s string) string { return strings.Replace(s, "&", "<&>", 1) },
		func(s string) string { return strings.Replace(s, "é", "e", 1) },
		func(s string) string { return "" },
		func(s string) string { return s },
	}
	for _, raw := range raws {
		have := xmlscan.DecodeText(raw)
		for i, edit := range edits {
			want := edit(have)
			got := keepRawText(raw, have, want, xmlscan.EscapeText(want))
			if xmlscan.DecodeText(got) != want {
				t.Errorf("raw %q edit %d: %q decodes to %q, want %q", raw, i, got, xmlscan.DecodeText(got), want)
			}
		}
	}
	if got := keepRawText("Shape A\r\n", "Shape A\n", "QQZ A\n", "QQZ A\n"); got != "QQZ A\r\n" {
		t.Errorf("Shape A CR LF: %q, want the CR LF kept", got)
	}
	if got := keepRawText("a&#32;b\r\n", "a b\n", "a c\n", "a c\n"); got != "a&#32;c\r\n" {
		t.Errorf("reference: %q, want a&#32;c CR LF", got)
	}
}
