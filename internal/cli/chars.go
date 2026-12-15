package cli

import (
	"fmt"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// CharsTag is the struct tag that marks a plan field whose strings reach
// a document's XML as they are: `chars:"xml"`. The decoder refuses,
// with invalid_operation at the string's path, any string in the
// field's value (at any depth: a list of lists, an object's members)
// that holds a character XML 1.0 cannot store. Fields whose format
// escapes such characters (xlsx cell text, _xHHHH_) or refuses them on
// their own terms are not tagged.
const CharsTag = "chars"

// CharFault returns why s cannot be stored in a document's XML, naming
// it as name: "name holds the character U+000B at byte 4, which a
// document cannot store (XML has no such character)", or "name is not valid UTF-8 at byte 4". It
// returns "" when every character of s can be stored
// (xmlscan.InvalidCharAt).
func CharFault(name, s string) string {
	i := xmlscan.InvalidCharAt(s)
	if i < 0 {
		return ""
	}
	r, size := utf8.DecodeRuneInString(s[i:])
	if r == utf8.RuneError && size <= 1 {
		return fmt.Sprintf("%s is not valid UTF-8 at byte %d", name, i)
	}
	return fmt.Sprintf("%s holds the character %U at byte %d, which a document cannot store (XML has no such character)", name, r, i)
}

// XMLText records an invalid_operation fault, at the string's own path,
// for every string in v (v itself, or at any depth inside a list or an
// object) that CharFault refuses, naming it as name. It reports whether
// v holds none. The walk is bounded by the parser's MaxDepth.
func (d *Decoder) XMLText(v *Value, path, name string) bool {
	switch v.Kind {
	case String:
		if msg := CharFault(name, v.Str); msg != "" {
			d.Fail(CodeInvalidOperation, path, v, "%s", msg)
			return false
		}
	case Array:
		ok := true
		for i, it := range v.Items {
			ok = d.XMLText(it, Index(path, i), name) && ok
		}
		return ok
	case Object:
		ok := true
		for _, m := range v.Members {
			ok = d.XMLText(m.Value, Join(path, m.Key), name) && ok
		}
		return ok
	}
	return true
}
