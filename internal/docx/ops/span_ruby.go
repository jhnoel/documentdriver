package ops

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/span"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// rubyGuard refuses a selection of paragraph p (id its address) that
// overlaps a ruby's text, its annotation or its base, in part or whole,
// and an insertion point (an empty s) strictly inside one: read shows a
// ruby as one placeholder whose text cannot be edited, and an edit there
// would split, drop or misplace it. A point at the ruby's start or end
// is outside it. The refusal is operation_failed at field, naming the
// ruby by its placeholder address.
func rubyGuard(p *tree.Node, id string, s span.Span, field string) error {
	para := span.Read(p)
	for i := 0; i < len(para.Segs); {
		ruby := enclosingRuby(para.Segs[i].Leaf, p)
		if ruby == nil {
			i++
			continue
		}
		start, end := para.Segs[i].Start, para.Segs[i].End
		for i++; i < len(para.Segs) && enclosingRuby(para.Segs[i].Leaf, p) == ruby; i++ {
			end = para.Segs[i].End
		}
		overlaps := s.Start < end && s.End > start
		if s.Empty() {
			overlaps = start < s.Start && s.Start < end
		}
		if overlaps {
			return reject("operation_failed", field, "blocked in paragraph %s: the selection overlaps the ruby %s, whose annotation and base text cannot be edited by a text operation — select text outside it", id, rubyName(p, id, ruby))
		}
	}
	return nil
}

// enclosingRuby is the w:ruby that holds leaf inside paragraph p, or nil.
func enclosingRuby(leaf, p *tree.Node) *tree.Node {
	for a := leaf.Parent(); a != nil && a != p; a = a.Parent() {
		if model.IsW(a, "ruby") {
			return a
		}
	}
	return nil
}

// rubyName is how a refusal names ruby of paragraph p: its placeholder
// address, <id>/opaque:N, or "in paragraph <id>" when it is not one of
// the paragraph's current placeholders (inside a deletion).
func rubyName(p *tree.Node, id string, ruby *tree.Node) string {
	list, _ := model.Placeholders(p)
	for i, ph := range list {
		if ph.Key == ruby {
			return id + "/opaque:" + strconv.Itoa(i+1)
		}
	}
	return "in paragraph " + id
}
