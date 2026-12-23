package xmlscan

import (
	"strings"
	"testing"
)

// TestIndent: what a blank may count in stays as written, the rest gets a
// line of its own; source that is not well formed is left alone.
func TestIndent(t *testing.T) {
	for _, c := range [][2]string{
		{`<a/>`, `<a/>`},
		{BOM + "<?xml version=\"1.0\"?>\n<a><b/> <c x='1'></c></a>\n", BOM + "<?xml version=\"1.0\"?>\n<a>\n  <b/>\n  <c x='1'></c>\n</a>"},
		{`<p><r><t xml:space="preserve"> </t><t> </t></r></p>`, "<p>\n  <r>\n    <t xml:space=\"preserve\"> </t>\n    <t> </t>\n  </r>\n</p>"},
		{`<a><b>x<i>y</i> <i/></b><b><![CDATA[ ]]><i/></b><!-- c --></a>`, "<a>\n  <b>x<i>y</i> <i/></b>\n  <b><![CDATA[ ]]><i/></b>\n  <!-- c -->\n</a>"},
		{`<a xml:space="preserve"> <b> <c/></b></a>`, `<a xml:space="preserve"> <b> <c/></b></a>`},
		{`<a/><b/>`, "<a/>\n<b/>"},
		{`<a><b></a>`, `<a><b></a>`},
		{`</a>`, `</a>`},
		{`<a><`, `<a><`},
		{``, ``},
	} {
		if got := Indent(c[0]); got != c[1] {
			t.Errorf("Indent(%q) = %q, want %q", c[0], got, c[1])
		}
	}
	deep := Indent(strings.Repeat("<a>", 500) + "<b/>" + strings.Repeat("</a>", 500))
	if !strings.Contains(deep, "\n"+strings.Repeat("  ", 32)+"<b/>\n") {
		t.Error("indented further than the deepest level")
	}
}
