package text

import (
	"sort"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// Why text.replace refuses a match that Find reports (contract section 8,
// pptx find's not_replaceable).
const (
	RefusedField            = "field"
	RefusedEquation         = "equation"
	RefusedLineBreak        = "line_break"
	RefusedParagraphBreak   = "paragraph_break"
	RefusedAlternateContent = "alternate_content"
)

// Find searches the text body for query, which the caller has passed
// through fold, as text.replace searches it. It returns the body's plain
// text (a paragraph or line break a line feed, an equation U+FFFC, a field
// the text it shows), whether that contains the query, and why
// text.replace refuses the query there: what the first match a
// replacement cannot keep touches, "" when none does. The empty query is
// found in every text that is not empty.
func Find(body *tree.Node, query string, fold func(string) string) (shown string, found bool, refused string) {
	var its [][]item
	eqs := placeholders(body)
	for c := range body.ElementsSeq() {
		if derive.Is(c, derive.DML, "p") {
			its = append(its, items(c, nil, eqs))
		}
	}
	plain, _ := searched(its, func(t string) string { return t })
	lines := func(s string) string { return strings.ReplaceAll(s, "\v", "\n") }
	shown = shownText(lines(plain))
	if query == "" {
		return shown, shown != "", ""
	}
	s, segs := searched(its, fold)
	if !strings.Contains(s, query) {
		// A line feed in the query is a line break too, which text.replace
		// does not find.
		if s = lines(s); !strings.Contains(s, query) {
			return shown, false, ""
		}
	}
	for from := 0; ; {
		i := strings.Index(s[from:], query)
		if i < 0 {
			return shown, true, ""
		}
		a := from + i
		from = a + len(query)
		if refused := refusedIn(segs, its, a, from); refused != "" {
			return shown, true, refused
		}
	}
}

// refusedIn names what locate refuses in the byte range [a, z) of the
// searched text, "" for nothing.
func refusedIn(segs []seg, its [][]item, a, z int) string {
	k := sort.Search(len(segs), func(i int) bool { return segs[i].start+segs[i].n > a })
	for ; k < len(segs) && segs[k].start < z; k++ {
		if h := segs[k].refused(its); h != "" {
			return h
		}
	}
	return ""
}

// refused says why a match touching the segment cannot be replaced in place,
// "" when it can. An empty run holds nothing: it is merged away.
func (sg seg) refused(its [][]item) string {
	if sg.n == 0 {
		return ""
	}
	switch sg.kind {
	case segPara:
		return RefusedParagraphBreak
	case segBreak:
		return RefusedLineBreak
	case segEq:
		return RefusedEquation
	}
	it := its[sg.para][sg.item]
	if it.mc != nil {
		return RefusedAlternateContent
	}
	if isField(it.el) {
		return RefusedField
	}
	return ""
}
