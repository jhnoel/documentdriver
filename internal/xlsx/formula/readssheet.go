package formula

import "strings"

// ReadsSheet reports whether src holds a reference qualified by sheet
// name (ignoring case) of this workbook, or by a 3-D span, which may
// hold it: the references of a formula on another sheet that an edit of
// name can move. Text that Translate makes from src has the same
// prefixes, so the answer for a shared formula's master holds for every
// member of its group.
func ReadsSheet(src, name string) bool {
	for _, t := range Lex(src) {
		if t.Kind != Ref {
			continue
		}
		pre, _, ok := SplitQualified(t.Text)
		if ok && !pre.HasBook && (pre.ThreeD() || pre.HasSheet() && strings.EqualFold(pre.First, name)) {
			return true
		}
	}
	return false
}
