package text

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// spaced returns want, an html to be written over body (nil for none), with
// each line feed in its text a space: in HTML a line feed is white space,
// and <br> the line break. A body whose text holds line feeds shows them
// as they are, so there want keeps its own: an edit of one word must not
// join the lines around it.
func spaced(body *tree.Node, want Body) Body {
	if !holdsLineFeed(want) || body != nil && holdsLineFeed(ReadBody(body)) {
		return want
	}
	var out Body
	for _, p := range want.Paras {
		runs := make([]Run, len(p.Runs))
		for i, r := range p.Runs {
			r.Text = strings.ReplaceAll(r.Text, "\n", " ")
			runs[i] = r
		}
		p.Runs = runs
		out.Paras = append(out.Paras, p)
	}
	return out
}

// holdsLineFeed reports whether the text of a run of b holds a line feed.
func holdsLineFeed(b Body) bool {
	for _, p := range b.Paras {
		for _, r := range p.Runs {
			if strings.Contains(r.Text, "\n") {
				return true
			}
		}
	}
	return false
}
