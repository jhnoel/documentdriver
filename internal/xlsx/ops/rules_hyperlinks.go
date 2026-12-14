package ops

import (
	"net/url"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// range.set_hyperlink's and range.delete_hyperlink's rules.
//
// URL safety is xlsx's own: docx (internal/docx/html.SafeURL) and vsdx
// (internal/vsdx/ops) each have a check of their own, and none is in a
// package xlsx may import. The schemes allowed are http, https and
// mailto; javascript:, file:, data:, vbscript:, a relative path and
// every other scheme are refused, since a cell link is followed by a
// click.
var setHyperlinkRules = []Rule{
	rule("at must be a cell or an area, not whole rows or columns", "at",
		func(o *RangeSetHyperlink) bool { return o.At.Kind != formula.Cells },
		`{"op":"range.set_hyperlink","at":"Budget!A:A","url":"https://example.com/"}`),
	rule("give url, location or both", "",
		func(o *RangeSetHyperlink) bool { return o.URL == nil && o.Location == nil },
		`{"op":"range.set_hyperlink","at":"Budget!A1","display":"Docs"}`),
	rule("url must be an absolute http, https or mailto URL without spaces or control characters", "url",
		func(o *RangeSetHyperlink) bool { return o.URL != nil && !SafeLinkURL(*o.URL) },
		`{"op":"range.set_hyperlink","at":"Budget!A1","url":"javascript:alert(1)"}`),
	rule("location must be a non-empty text without control characters", "location",
		func(o *RangeSetHyperlink) bool { return o.Location != nil && !linkText(*o.Location) },
		`{"op":"range.set_hyperlink","at":"Budget!A1","location":""}`),
	rule("display must be a non-empty text without control characters; leave it out for none", "display",
		func(o *RangeSetHyperlink) bool { return o.Display != nil && !linkText(*o.Display) },
		`{"op":"range.set_hyperlink","at":"Budget!A1","url":"https://example.com/","display":""}`),
	rule("tooltip must be a non-empty text without control characters; leave it out for none", "tooltip",
		func(o *RangeSetHyperlink) bool { return o.Tooltip != nil && !linkText(*o.Tooltip) },
		`{"op":"range.set_hyperlink","at":"Budget!A1","url":"https://example.com/","tooltip":""}`),
}

// deleteHyperlinkRules are range.delete_hyperlink's rules.
var deleteHyperlinkRules = []Rule{
	rule("at must be a cell or an area, not whole rows or columns", "at",
		func(o *RangeDeleteHyperlink) bool { return o.At.Kind != formula.Cells },
		`{"op":"range.delete_hyperlink","at":"Budget!1:1"}`),
}

// SafeLinkURL reports whether s is a URL a cell hyperlink may target:
// an absolute http or https URL with a host, or a mailto URL with an
// address, with no space, control character or character XML 1.0
// cannot hold. The scheme is matched ignoring case.
func SafeLinkURL(s string) bool {
	if !linkText(s) || strings.ContainsAny(s, "  ") {
		return false
	}
	u, err := url.Parse(s)
	if err != nil {
		return false
	}
	switch strings.ToLower(u.Scheme) {
	case "http", "https":
		return u.Host != "" && u.Opaque == ""
	case "mailto":
		return u.Opaque != "" || u.Path != ""
	}
	return false
}

// linkText reports whether s is a non-empty attribute text with no
// control character (C0, DEL, C1) and only characters XML 1.0 holds.
func linkText(s string) bool {
	if s == "" || !xmlscan.ValidChars(s) {
		return false
	}
	for _, r := range s {
		if r < 0x20 || (r >= 0x7f && r < 0xa0) {
			return false
		}
	}
	return true
}
