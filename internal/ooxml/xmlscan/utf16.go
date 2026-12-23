package xmlscan

import (
	"strings"
	"unicode/utf16"
	"unicode/utf8"
)

// IsUTF16 reports whether src starts with a UTF-16 byte order mark, little
// or big endian. XML asks for one on every UTF-16 entity, so nothing else
// is taken for UTF-16.
func IsUTF16(src string) bool {
	return strings.HasPrefix(src, "\xFF\xFE") || strings.HasPrefix(src, "\xFE\xFF")
}

// utf16Runes calls yield with each character of src after its UTF-16 byte
// order mark, and reports whether src is well formed: it has the mark, a
// whole number of units and no surrogate without its pair.
func utf16Runes(src string, yield func(r rune)) bool {
	if !IsUTF16(src) || len(src)%2 != 0 {
		return false
	}
	lo, hi := 0, 1
	if src[0] == 0xFE {
		lo, hi = 1, 0
	}
	for i := 2; i < len(src); i += 2 {
		r := rune(src[i+lo]) | rune(src[i+hi])<<8
		if utf16.IsSurrogate(r) {
			if i += 2; i >= len(src) {
				return false
			}
			if r = utf16.DecodeRune(r, rune(src[i+lo])|rune(src[i+hi])<<8); r == utf8.RuneError {
				return false
			}
		}
		yield(r)
	}
	return true
}

// UTF16Size returns the length of DecodeUTF16's text, without decoding:
// what a limit on the text is checked against. It is at most one and a
// half times the length of src.
func UTF16Size(src string) (n int, ok bool) {
	ok = utf16Runes(src, func(r rune) { n += utf8.RuneLen(r) })
	return n, ok
}

// DecodeUTF16 returns src, which starts with a UTF-16 byte order mark, as
// UTF-8 without the mark, and false when src is not well-formed UTF-16.
// An XML declaration keeps the encoding it names (DeclareUTF8).
func DecodeUTF16(src string) (string, bool) {
	n, ok := UTF16Size(src)
	if !ok {
		return "", false
	}
	var b strings.Builder
	b.Grow(n)
	utf16Runes(src, func(r rune) { b.WriteRune(r) })
	return b.String(), true
}

// DeclareUTF8 returns src with the encoding its XML declaration names, if
// it has one that names any, replaced by UTF-8: the text of a part that was
// decoded from UTF-16 is read, and written, as UTF-8.
func DeclareUTF8(src string) string {
	if !strings.HasPrefix(src, "<?xml") {
		return src
	}
	end := strings.Index(src, "?>")
	if end < 0 {
		return src
	}
	i := strings.Index(src[:end], "encoding")
	if i < 0 {
		return src
	}
	j := i + len("encoding")
	for j < end && IsSpace(src[j]) {
		j++
	}
	if j >= end || src[j] != '=' {
		return src
	}
	j++
	for j < end && IsSpace(src[j]) {
		j++
	}
	if j >= end || src[j] != '"' && src[j] != '\'' {
		return src
	}
	k := strings.IndexByte(src[j+1:end], src[j])
	if k < 0 {
		return src
	}
	return src[:j+1] + "UTF-8" + src[j+1+k:]
}
