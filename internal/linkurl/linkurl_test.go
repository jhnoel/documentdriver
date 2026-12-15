package linkurl

import (
	"strings"
	"testing"
	"unicode"
)

// TestScheme checks RFC 3986 section 3.1 row by row: a letter, then
// letters, digits, +, - or ., before the first colon.
func TestScheme(t *testing.T) {
	for _, tc := range []struct {
		in, want string
		ok       bool
	}{
		{"https://a/", "https", true},
		{"HTTP://A", "HTTP", true},
		{"mailto:a@b", "mailto", true},
		{"svn+ssh://x", "svn+ssh", true},
		{"a.b-c:x", "a.b-c", true},
		{`C:\x`, "C", true},
		{"c:/x", "c", true},
		{"", "", false},
		{":x", "", false},
		{"1http://x", "", false},
		{"a/b:c", "", false},
		{`\\srv\x`, "", false},
		{"../sibling.vsdx", "", false},
		{"sibling.docx", "", false},
		{" https://a/", "", false},
		{"java\tscript:x", "", false},
		{"#frag", "", false},
		{"é:x", "", false},
	} {
		got, ok := Scheme(tc.in)
		if got != tc.want || ok != tc.ok {
			t.Errorf("Scheme(%q) = %q, %v; want %q, %v", tc.in, got, ok, tc.want, tc.ok)
		}
	}
}

// TestAllowed checks the one list (http, https, mailto, tel, any case),
// that a target with no scheme (relative, drive, UNC) is refused, as is
// every other scheme and a control character anywhere.
func TestAllowed(t *testing.T) {
	for _, tc := range []struct {
		in   string
		want bool
	}{
		{"https://a/", true},
		{"http://a/b?c=1#d", true},
		{"HTTPS://A/", true},
		{"mailto:a@b", true},
		{"MailTo:a@b", true},
		{"tel:1", true},
		{"tel:+1-555-0100", true},
		{"  https://a/  ", true},
		{"https://a/€", true},
		{"javascript:x", false},
		{"JavaScript:x", false},
		{" javascript:x", false},
		{"data:x", false},
		{"file:///x", false},
		{"vbscript:x", false},
		{"ftp://a/", false},
		{"httpx://a/", false},
		{`C:\x`, false},
		{"c:/x", false},
		{`\\srv\x`, false},
		{"../sibling.vsdx", false},
		{"sibling.docx", false},
		{"/abs/x", false},
		{"//host/x", false},
		{"#frag", false},
		{"", false},
		{"https://a/\x01", false},
		{"https://a/\x7f", false},
		{"https://a/\u0085", false},
		{"\thttps://a/", false},
		{"java\tscript:x", false},
		{"java\nscript:x", false},
	} {
		if got := Allowed(tc.in); got != tc.want {
			t.Errorf("Allowed(%q) = %v, want %v", tc.in, got, tc.want)
		}
	}
}

// FuzzAllowed checks Allowed against its definition on any text: an
// allowed target has no control character and, trimmed of ASCII spaces,
// starts with one of the schemes and a colon (ASCII case ignored); and
// Scheme returns a prefix of its input made of scheme characters.
func FuzzAllowed(f *testing.F) {
	for _, s := range []string{
		"https://a/", "mailto:a@b", "tel:1", "javascript:x", "data:x", "file:///x",
		"vbscript:x", `C:\x`, `\\srv\x`, "../sibling.vsdx", "sibling.docx", "#frag",
		"", " https://a/", "https://a/\x01", "HtTpS:x", "java\tscript:x", "\u212aa:x",
	} {
		f.Add(s)
	}
	f.Fuzz(func(t *testing.T, s string) {
		if sc, ok := Scheme(s); ok {
			if !strings.HasPrefix(s, sc+":") || sc == "" {
				t.Fatalf("Scheme(%q) = %q: not the text before the first colon", s, sc)
			}
			for _, c := range sc {
				if c > 0x7f || !(unicode.IsLetter(c) || unicode.IsDigit(c) || strings.ContainsRune("+-.", c)) {
					t.Fatalf("Scheme(%q) = %q holds %q", s, sc, c)
				}
			}
		}
		if !Allowed(s) {
			return
		}
		if strings.ContainsFunc(s, unicode.IsControl) {
			t.Fatalf("Allowed(%q) with a control character", s)
		}
		low := asciiLower(strings.Trim(s, " "))
		for _, w := range []string{"http:", "https:", "mailto:", "tel:"} {
			if strings.HasPrefix(low, w) {
				return
			}
		}
		t.Fatalf("Allowed(%q) without an allowed scheme", s)
	})
}

// asciiLower lowers ASCII letters only, the fold Allowed uses.
func asciiLower(s string) string {
	b := []byte(s)
	for i, c := range b {
		if c >= 'A' && c <= 'Z' {
			b[i] = c + 32
		}
	}
	return string(b)
}
