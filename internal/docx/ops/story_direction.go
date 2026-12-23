package ops

import (
	"fmt"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// maxLostDirections is how many paragraphs a lost-direction hazard names.
const maxLostDirections = 10

// lostDirection is the lost-direction hazard of op writing the story
// root of part anew: the paragraphs of root whose current content sets a
// text direction (paragraphDirection), which the new ones do not have.
// False when none does.
func lostDirection(op, part string, root *tree.Node) (Hazard, bool) {
	var lost []string
	n := 0
	root.Walk(func(p *tree.Node) bool {
		if !model.IsW(p, "p") {
			return !model.IsRevDel(p)
		}
		n++
		if set := paragraphDirection(p); len(set) > 0 {
			lost = append(lost, fmt.Sprintf("paragraph %d (%s)", n, strings.Join(set, ", ")))
		}
		return false
	})
	if len(lost) == 0 {
		return Hazard{}, false
	}
	if more := len(lost) - maxLostDirections; more > 0 {
		lost = append(lost[:maxLostDirections], fmt.Sprintf("%d more", more))
	}
	return Hazard{Kind: "lost-direction", ID: part, Detail: op + " wrote the story anew, since the html does not pair with its paragraphs one by one; the text direction of these is not kept: " + strings.Join(lost, ", ")}, true
}

// paragraphDirection names the elements that set a direction in
// paragraph p's current content: its own w:bidi, w:rtl on a run, and
// w:bdo and w:dir around one. Deleted text and the paragraphs of a text
// box, which stay with their drawing, do not count.
func paragraphDirection(p *tree.Node) []string {
	var out []string
	add := func(name string) {
		if !slices.Contains(out, name) {
			out = append(out, name)
		}
	}
	if ppr := model.ChildW(p, "pPr"); ppr != nil && model.ChildW(ppr, "bidi") != nil {
		add("w:bidi")
	}
	p.Walk(func(n *tree.Node) bool {
		switch {
		case n == p:
			return true
		case model.IsW(n, "r"):
			if runDirected(n) {
				add("w:rtl")
			}
			for d := directionOf(n); d != nil; d = directionOf(d.Parent()) {
				add("w:" + d.Local())
			}
			return false
		}
		return !model.IsRevDel(n) && !model.IsW(n, "pPr")
	})
	return out
}
