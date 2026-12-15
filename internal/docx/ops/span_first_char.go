package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/span"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// firstCharacterRange returns where the text replacing the isolated
// span s of para goes (rulings B8: it takes the place of the first
// selected character): the all-view end of the selected characters from
// the first on that share its hyperlink, and that hyperlink (nil when
// the first character is in none). A selection starting before a link
// puts the new text before the link; one starting in a link puts it in
// the link, after the link's deleted characters. Characters already
// deleted are passed over in finding the first. With no live character
// in s, it is s's end and no link.
func firstCharacterRange(para *span.Para, s span.Span) (end int, link *tree.Node) {
	end = s.End
	first := true
	for _, g := range para.Segs {
		if g.Start == g.End || g.Start < s.Start || g.End > s.End {
			continue
		}
		in := enclosingW(g.Leaf, para.Node, "hyperlink")
		if first {
			if g.Wrap == model.WrapDel {
				continue
			}
			first, link, end = false, in, g.End
			continue
		}
		if in != link {
			break
		}
		end = g.End
	}
	return end, link
}
