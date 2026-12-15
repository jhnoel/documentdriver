package ops

import (
	"net/url"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/linkurl"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// range.set_hyperlink's and range.delete_hyperlink's rules.
//
// A url's scheme is judged when the op runs (SafeLinkURL, rulings F3
// and R5): a url the link at at already stores is kept whatever it is
// (rulings R4), so only the target tells a kept url from a new one.
// The plan checks only that a url is a text the sheet can hold.
var setHyperlinkRules = []Rule{
	rule("at must be a cell or an area, not whole rows or columns", "at",
		func(o *RangeSetHyperlink) bool { return o.At.Kind != formula.Cells },
		`{"op":"range.set_hyperlink","at":"Budget!A:A","url":"https://example.com/"}`),
	rule("give url, location or both", "",
		func(o *RangeSetHyperlink) bool { return o.URL == nil && o.Location == nil },
		`{"op":"range.set_hyperlink","at":"Budget!A1","display":"Docs"}`),
	rule("url must be a non-empty text without control characters", "url",
		func(o *RangeSetHyperlink) bool { return o.URL != nil && !linkText(*o.URL) },
		`{"op":"range.set_hyperlink","at":"Budget!A1","url":""}`),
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

// SafeLinkURL reports whether s may be written as a new cell link
// target: a scheme linkurl.Allowed takes (http, https, mailto or tel;
// a target with no scheme is refused), in the form Excel follows: an
// absolute http or https URL with a host, or a mailto or tel URL with
// something after the colon, with no space, control character or
// character XML 1.0 cannot hold. The scheme is matched ignoring case.
func SafeLinkURL(s string) bool {
	if !linkText(s) || strings.ContainsAny(s, "  ") || !linkurl.Allowed(s) {
		return false
	}
	u, err := url.Parse(s)
	if err != nil {
		return false
	}
	if s := ascii.Lower(u.Scheme); s == "http" || s == "https" {
		return u.Host != "" && u.Opaque == ""
	}
	return u.Opaque != "" || u.Path != ""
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
