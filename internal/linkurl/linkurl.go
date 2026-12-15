// Package linkurl is the one rule, shared by all four tools, for the
// hyperlink targets a plan may newly write (rulings F3, owner decision
// 2026-12-15): a URL whose scheme is http, https, mailto or tel. A
// target with any other scheme (javascript:, data:, file:, vbscript:,
// ...) or with no scheme at all (a relative path, a drive path C:\...,
// a UNC path \\server\...) is refused, as is one with a control
// character. The rule judges new values only: a stored target outside
// it is shown as stored and kept when sent back (rulings R4), which
// each tool decides from its own target.
package linkurl

import (
	"strings"
	"unicode"

	"github.com/jhnoel/documentdriver/internal/ascii"
)

// schemes are the schemes a plan may newly write, in lower case.
var schemes = []string{"http", "https", "mailto", "tel"}

// Schemes returns the schemes a plan may newly write as a link target,
// in lower case, for messages and help.
func Schemes() []string { return append([]string(nil), schemes...) }

// Scheme returns the scheme of target as RFC 3986 section 3.1 defines
// it: the text before the first colon when it is an ASCII letter
// followed by ASCII letters, digits, "+", "-" or "."; ok is false when
// target has none (no colon, or text before it that is not a scheme,
// such as a path segment). The scheme is returned as written. A drive
// path (C:\x) has the one-letter scheme "C".
func Scheme(target string) (scheme string, ok bool) {
	colon := strings.IndexByte(target, ':')
	if colon <= 0 || !ascii.IsAlpha(rune(target[0])) {
		return "", false
	}
	for _, c := range target[1:colon] {
		if !ascii.IsAlnum(c) && c != '+' && c != '-' && c != '.' {
			return "", false
		}
	}
	return target[:colon], true
}

// Allowed reports whether target may be written as a new link target:
// it has no control character (Unicode category Cc: C0, DEL, C1) and,
// once leading and trailing ASCII spaces are set aside (browsers and
// Office ignore them), its scheme (Scheme, matched ignoring ASCII case)
// is http, https, mailto or tel. A target with no scheme is refused.
func Allowed(target string) bool {
	if strings.ContainsFunc(target, unicode.IsControl) {
		return false
	}
	s, ok := Scheme(strings.Trim(target, " "))
	if !ok {
		return false
	}
	for _, w := range schemes {
		if ascii.EqualFold(s, w) {
			return true
		}
	}
	return false
}
