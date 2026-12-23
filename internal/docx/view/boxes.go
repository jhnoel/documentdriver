package view

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Text boxes (model.TextBoxes). The markup shows each box a rendered
// paragraph holds in an <aside data-box> after the story of that
// paragraph: after the body's last section, or right after the header,
// footer or note. The paragraph itself shows only the placeholder of the
// drawing, whose address data-box repeats.

// inView reports whether view v shows the text box content of paragraph
// host: whether no tracked deletion (final) or insertion (original) of
// the paragraph removes the run holding it.
func inView(content, host *tree.Node, v View) bool {
	if v == Markup {
		return true
	}
	for a := content.Parent(); a != nil && a != host; a = a.Parent() {
		if v == Final && model.IsRevDel(a) || v == Original && model.IsRevIns(a) {
			return false
		}
	}
	return true
}

// boxAsides renders the text boxes paras hold, those inside a box after
// the box holding it: an "\n<aside data-box>" each. The blocks' spans
// are relative to the returned markup, a table's inner blocks after it
// (Block.Inner stays empty). A box is rendered once for one seen.
func (c *partCtx) boxAsides(paras []*tree.Node, seen map[*tree.Node]bool) (string, []Block) {
	if len(c.boxes) == 0 {
		return "", nil
	}
	var html strings.Builder
	var blocks []Block
	c.addBoxAsides(paras, seen, &html, &blocks)
	return html.String(), blocks
}

// addBoxAsides is boxAsides writing to html and blocks. It recurses into
// a box's own boxes, only over a tree the tokenizer built.
func (c *partCtx) addBoxAsides(paras []*tree.Node, seen map[*tree.Node]bool, html *strings.Builder, blocks *[]Block) {
	for _, p := range paras {
		held := c.boxes[p]
		if len(held) == 0 || seen[p] {
			continue
		}
		seen[p] = true
		e := &emitter{c: c, view: c.r.view, para: p}
		for _, content := range held {
			if !inView(content, p, c.r.view) {
				continue
			}
			html.WriteString("\n<aside data-box=\"" + escapeAttr(e.boxRef(content)) + "\">")
			outer := c.inBox
			c.inBox = true
			b := c.renderBlocks(content)
			c.inBox = outer
			at := html.Len()
			html.WriteString(b.html)
			html.WriteString("</aside>")
			var inside []*tree.Node
			for _, blk := range b.blocks {
				*blocks = append(*blocks, Block{Start: at + blk.Start, End: at + blk.End, Paragraphs: blk.Paragraphs})
				for _, n := range blk.Inner {
					*blocks = append(*blocks, Block{Start: at + blk.Start + n.Start, End: at + blk.Start + n.End, Paragraphs: n.Paragraphs})
				}
				inside = append(inside, blk.Paragraphs...)
			}
			c.addBoxAsides(inside, seen, html, blocks)
		}
	}
}

// boxRef is the address of the placeholder of the paragraph being
// emitted that holds the text box content; where the placeholder has
// none (a drawing in a field), the paragraph's; "" when neither has one.
func (e *emitter) boxRef(content *tree.Node) string {
	for a := content.Parent(); a != nil && a != e.para; a = a.Parent() {
		if ref, ok := e.placeholderRef(a); ok {
			return ref
		}
	}
	return e.c.paraIDs[e.para].ID
}

// boxRegions returns the regions of blocks (boxAsides), whose markup
// starts at in the document's, for part and section.
func boxRegions(blocks []Block, at int, part string, section int) []Region {
	out := make([]Region, len(blocks))
	for i, b := range blocks {
		out[i] = Region{Kind: RegionBox, Start: at + b.Start, End: at + b.End, Part: part, Section: section, Paragraphs: b.Paragraphs}
	}
	return out
}

// TextBoxParagraphs returns the paragraphs of the text boxes read shows
// for the paragraphs paras of one story in view v, box by box in the
// order of the markup's asides. held are the boxes by the paragraph
// holding them (model.TextBoxes.ByHost).
func TextBoxParagraphs(paras []*tree.Node, held map[*tree.Node][]*tree.Node, v View) []*tree.Node {
	if len(held) == 0 {
		return nil
	}
	var out []*tree.Node
	var add func([]*tree.Node)
	add = func(ps []*tree.Node) { // as deep as the boxes nest
		for _, p := range ps {
			for _, content := range held[p] {
				if !inView(content, p, v) {
					continue
				}
				var inside []*tree.Node
				for _, q := range model.ParagraphsIn(content) {
					inside = append(inside, q.Node)
				}
				out = append(out, inside...)
				add(inside)
			}
		}
	}
	add(paras)
	return out
}
