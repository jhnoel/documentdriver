package edit

import (
	"fmt"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/numfmt"
)

// numFmtID returns the id a style of t gives number format code by: the
// first built-in id with that code which t does not give another code,
// else the lowest custom id with it, else the next free custom id, with
// the <numFmt> to append (newFmt, "" for an id t has already).
func numFmtID(t StyleTable, code string) (id int, newFmt string, err error) {
	for i := range 164 {
		if s, ok := numfmt.BuiltIn(i); ok && s == code && keepsBuiltIn(t, i) {
			return i, "", nil
		}
	}
	id = -1
	maxID := 163
	for n, s := range t.NumFmts {
		maxID = max(maxID, n)
		if s == code && (id < 0 || n < id) {
			id = n
		}
	}
	if id >= 0 {
		return id, "", nil
	}
	if maxID == int(^uint(0)>>1) {
		return 0, "", fmt.Errorf("number format id overflow")
	}
	id = maxID + 1
	return id, fmt.Sprintf(`<numFmt numFmtId="%d" formatCode="%s"/>`, id, xmlscan.EscapeAttrMinimal(code, '"')), nil
}

// keepsBuiltIn reports whether id names its built-in number format in t:
// t's numFmts do not give it another code.
func keepsBuiltIn(t StyleTable, id int) bool {
	stored, given := t.NumFmts[id]
	code, _ := numfmt.BuiltIn(id)
	return !given || stored == code
}

// keepsKind reports whether id shows the kind of value its built-in number
// format shows in t: a file may give a date id its own date format.
func keepsKind(t StyleTable, id int) bool {
	stored, given := t.NumFmts[id]
	code, _ := numfmt.BuiltIn(id)
	return !given || numfmt.Classify(stored) == numfmt.Classify(code)
}
