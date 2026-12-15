package ops_test

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// TestSafeLinkURL: the schemes a cell link may target, and what is
// refused.
func TestSafeLinkURL(t *testing.T) {
	for s, want := range map[string]bool{
		"https://example.com/":              true,
		"http://example.com/a?b=1&c=2#frag": true,
		"HTTPS://EXAMPLE.COM":               true,
		"tel:+1-555-0100":                   true,
		"tel:":                              false,
		"mailto:ada@example.com":            true,
		"mailto:ada@example.com?subject=Hi": true,
		"https://example.com/%E2%82%AC":     true,
		"https://example.com/€":             true,
		"javascript:alert(1)":               false,
		"JavaScript:alert(1)":               false,
		"vbscript:msgbox":                   false,
		"file:///etc/passwd":                false,
		"file:///C:/Temp/Book1.xlsx":        false,
		"data:text/html,<b>x</b>":           false,
		"Book2.xlsx":                        false,
		"//example.com/x":                   false,
		"https:/x":                          false,
		"http:example.com":                  false,
		"mailto:":                           false,
		"ftp://example.com/":                false,
		"":                                  false,
		"https://example.com/a b":           false,
		"https://example.com/\tb":           false,
		"https://example.com/\x01":          false,
		"https://example.com/\u0085":        false,
		" https://example.com/":             false,
		"https://exa mple.com/":             false,
	} {
		if got := ops.SafeLinkURL(s); got != want {
			t.Errorf("SafeLinkURL(%q) = %v, want %v", s, got, want)
		}
	}
}

// TestLinkElement: attributes in the schema's order, escaped; an r:id
// in the prefix bound in scope, or with its own declaration.
func TestLinkElement(t *testing.T) {
	for _, c := range []struct {
		p, rp string
		spec  ops.LinkSpec
		want  string
	}{
		{"", "r", ops.LinkSpec{Ref: "A1", RID: "rId2", Display: `a"<&>`, Tooltip: "t"},
			`<hyperlink ref="A1" r:id="rId2" tooltip="t" display="a&quot;&lt;&amp;&gt;"/>`},
		{"x:", "", ops.LinkSpec{Ref: "B2:C3", RID: "rId1"},
			`<x:hyperlink xmlns:r="` + sml.NSRel + `" ref="B2:C3" r:id="rId1"/>`},
		{"", "", ops.LinkSpec{Ref: "A1", Location: "'Q 1'!A1"},
			`<hyperlink ref="A1" location="'Q 1'!A1"/>`},
	} {
		got, err := ops.LinkElement(c.p, c.rp, sml.NSRel, c.spec, false)
		if err != nil || got != c.want {
			t.Errorf("LinkElement(%+v) = %s, %v\nwant %s", c.spec, got, err, c.want)
		}
	}
}

// TestRelPrefix: the innermost binding of a relationships namespace.
func TestRelPrefix(t *testing.T) {
	root := `<w xmlns="` + sml.NSMain + `" xmlns:r="` + sml.NSRel + `">`
	if p, ns := ops.RelPrefix(root, `<hyperlinks>`); p != "r" || ns != sml.NSRel {
		t.Errorf("root: %q %q", p, ns)
	}
	if p, ns := ops.RelPrefix(root, `<hyperlinks xmlns:s="`+sml.NSRelStrict+`">`); p != "s" || ns != sml.NSRelStrict {
		t.Errorf("element: %q %q", p, ns)
	}
	if p, ns := ops.RelPrefix(`<w xmlns="`+sml.NSMain+`">`, ""); p != "" || ns != sml.NSRel {
		t.Errorf("none: %q %q", p, ns)
	}
}

// TestSpliceLinks: removal and insertion keep every other byte; the
// new link goes where the first removed one was, or last; an emptied
// element goes; a self-closing one opens.
func TestSpliceLinks(t *testing.T) {
	const decls = ` xmlns:r="` + sml.NSRel + `"`
	xml := `<hyperlinks>  <hyperlink ref="A1" r:id="rId1"/><hyperlink ref='B2' location="S!A1"/> <hyperlink ref="C3"/></hyperlinks>`
	list, err := sheet.ReadHyperlinks(xml, decls)
	if err != nil {
		t.Fatal(err)
	}
	const n = `<hyperlink ref="Z9"/>`
	for _, c := range []struct {
		remove []int
		add    string
		want   string
	}{
		{nil, n, `<hyperlinks>  <hyperlink ref="A1" r:id="rId1"/><hyperlink ref='B2' location="S!A1"/> <hyperlink ref="C3"/>` + n + `</hyperlinks>`},
		{[]int{1}, n, `<hyperlinks>  <hyperlink ref="A1" r:id="rId1"/>` + n + ` <hyperlink ref="C3"/></hyperlinks>`},
		{[]int{0, 2}, n, `<hyperlinks>  ` + n + `<hyperlink ref='B2' location="S!A1"/> </hyperlinks>`},
		{[]int{1}, "", `<hyperlinks>  <hyperlink ref="A1" r:id="rId1"/> <hyperlink ref="C3"/></hyperlinks>`},
		{[]int{0, 1, 2}, "", ``},
	} {
		got, err := ops.SpliceLinks(xml, list, c.remove, c.add, "unused")
		if err != nil || got != c.want {
			t.Errorf("remove %v add %q:\n got %s %v\nwant %s", c.remove, c.add, got, err, c.want)
		}
	}
	wrapped, err := ops.LinkElement("x:", "", sml.NSRel, ops.LinkSpec{Ref: "Z9"}, true)
	if err != nil || wrapped != `<x:hyperlinks><x:hyperlink ref="Z9"/></x:hyperlinks>` {
		t.Errorf("wrapped %s %v", wrapped, err)
	}
	if got, _ := ops.SpliceLinks("", sheet.HyperlinkList{}, nil, n, wrapped); got != wrapped {
		t.Errorf("new element %s", got)
	}
	empty := `<x:hyperlinks/>`
	el, err := sheet.ReadHyperlinks(empty, ` xmlns:x="`+sml.NSMain+`"`)
	if err != nil {
		t.Fatal(err)
	}
	if got, _ := ops.SpliceLinks(empty, el, nil, n, wrapped); got != wrapped {
		t.Errorf("self-closing %s", got)
	}
}

// TestLinksInside: links inside the rectangle, in order; a crossing one
// refuses with its range; one whose range does not parse is left.
func TestLinksInside(t *testing.T) {
	xml := `<hyperlinks><hyperlink ref="A1"/><hyperlink ref="B2:C3"/><hyperlink ref="bad"/><hyperlink ref="E5"/></hyperlinks>`
	list, err := sheet.ReadHyperlinks(xml, "")
	if err != nil {
		t.Fatal(err)
	}
	if in, err := ops.LinksInside(list.Links, "S", 1, 1, 3, 3); err != nil || len(in) != 2 || in[0] != 0 || in[1] != 1 {
		t.Errorf("inside %v %v", in, err)
	}
	if in, err := ops.LinksInside(list.Links, "S", 6, 6, 9, 9); err != nil || len(in) != 0 {
		t.Errorf("outside %v %v", in, err)
	}
	_, err = ops.LinksInside(list.Links, "S", 3, 3, 5, 5)
	var r *ops.Rejection
	if !errors.As(err, &r) || r.Code != cli.CodeOperationFailed || r.Field != "at" || r.Detail != "S!B2:C3" {
		t.Errorf("crossing: %v", err)
	}
}
