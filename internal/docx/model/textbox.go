package model

import (
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Text boxes. A text box is a w:txbxContent somewhere inside a run of a
// paragraph, with paragraphs and tables of its own. Word stores most boxes
// twice: in the mc:Choice of an mc:AlternateContent inside the run
// (DrawingML) and again in its mc:Fallback (VML) for older programs. The
// first branch that holds a box is the copy read shows and plans address;
// the boxes of the other branches are its stored copies.

// TextBox is a text box read shows: its content and the paragraph
// holding it (a box's paragraph, for a box inside a box).
type TextBox struct {
	Content, Host *tree.Node
}

// BoxCopy pairs the text boxes of the shown branch of one
// mc:AlternateContent with those of another of its branches: the
// outermost w:txbxContent elements of each, in document order.
type BoxCopy struct {
	Host         *tree.Node
	Shown, Other []*tree.Node
	branch       *tree.Node // Other's
}

// TextBoxes are the text boxes under one element.
type TextBoxes struct {
	// List are the boxes read shows, in document order, a box inside a
	// box after the one holding it.
	List []TextBox
	// Copies pairs shown boxes with their stored copies, in document
	// order, those inside a shown box included.
	Copies []BoxCopy
	// Left are the branches with content that read leaves out of an
	// mc:AlternateContent outside a run, where its effective branch is
	// content of the story (AlternateContentBranch).
	Left []LeftBranch
	// hidden are the branches holding stored copies, and those of Left.
	hidden map[*tree.Node]bool
}

// LeftBranch is a branch read leaves out and the paragraph around it (nil
// for one between paragraphs).
type LeftBranch struct {
	Branch, Host *tree.Node
}

// FindTextBoxes returns the text boxes under root, in one walk. The
// result is never nil. It recurses only over a tree the tokenizer built.
func FindTextBoxes(root *tree.Node) *TextBoxes {
	b := &TextBoxes{}
	if root != nil {
		b.collect(root, nil, false)
	}
	return b
}

// collect adds the text boxes under n, whose nearest paragraph is host;
// inRun is set inside a run of it.
func (b *TextBoxes) collect(n, host *tree.Node, inRun bool) {
	for c := range n.ChildrenSeq() {
		switch {
		case c.Kind() != tree.ElementNode || c.FirstChild() == nil:
		case IsW(c, "p"):
			b.collect(c, c, false)
		case IsW(c, "r"):
			b.collect(c, host, host != nil)
		case IsW(c, "txbxContent"):
			b.List = append(b.List, TextBox{Content: c, Host: host})
			b.collect(c, nil, false)
		case inRun && IsLocal(c, "AlternateContent"):
			b.alternate(c, host)
		case IsLocal(c, "AlternateContent"):
			shown := AlternateContentBranch(c)
			for br := range c.ChildrenSeq() {
				switch {
				case br == shown:
					b.collect(br, host, false)
				case isBranch(br) && holds(br, "p", "r"):
					b.Left = append(b.Left, LeftBranch{Branch: br, Host: host})
					b.hide(br)
				}
			}
		default:
			b.collect(c, host, inRun)
		}
	}
}

// alternate adds the text boxes of the mc:AlternateContent ac inside a
// run of host: those of its first branch that holds any, and the pairs
// with the later branches that do.
func (b *TextBoxes) alternate(ac, host *tree.Node) {
	var shown []*tree.Node
	at := -1
	for br := range ac.ChildrenSeq() {
		if !isBranch(br) {
			continue
		}
		if at < 0 {
			from, pair := len(b.List), len(b.Copies)
			b.Copies = append(b.Copies, BoxCopy{}) // before the pairs inside its boxes
			b.collect(br, host, true)
			if len(b.List) == from {
				b.Copies = b.Copies[:pair]
				continue
			}
			at = pair
			for _, x := range b.List[from:] {
				if x.Host == host { // not a box inside one of them
					shown = append(shown, x.Content)
				}
			}
			continue
		}
		other := outerBoxes(br)
		if len(other) == 0 {
			continue
		}
		b.hide(br)
		if b.Copies[at].Shown == nil {
			b.Copies[at] = BoxCopy{Host: host, Shown: shown, Other: other, branch: br}
		} else {
			b.Copies = append(b.Copies, BoxCopy{Host: host, Shown: shown, Other: other, branch: br})
		}
	}
	if at >= 0 && b.Copies[at].Shown == nil { // no other branch holds a copy
		b.Copies = append(b.Copies[:at], b.Copies[at+1:]...)
	}
}

// hide records br as a branch read does not show.
func (b *TextBoxes) hide(br *tree.Node) {
	if b.hidden == nil {
		b.hidden = map[*tree.Node]bool{}
	}
	b.hidden[br] = true
}

// isBranch reports whether n is a branch of an mc:AlternateContent.
func isBranch(n *tree.Node) bool {
	return n.Kind() == tree.ElementNode && (IsLocal(n, "Choice") || IsLocal(n, "Fallback"))
}

// outerBoxes returns the outermost w:txbxContent elements under n.
func outerBoxes(n *tree.Node) []*tree.Node {
	var out []*tree.Node
	n.Walk(func(c *tree.Node) bool {
		if IsW(c, "txbxContent") {
			out = append(out, c)
			return false
		}
		return true
	})
	return out
}

// IsCopy reports whether n is a branch of an mc:AlternateContent that
// read does not show: its text boxes are stored copies of those read
// shows, or it is one of Left.
func (b *TextBoxes) IsCopy(n *tree.Node) bool { return b.hidden[n] }

// Unedited returns the branches no operation changes: Left, and those
// whose stored copies read differently from the boxes shown.
func (b *TextBoxes) Unedited() map[*tree.Node]bool {
	out := map[*tree.Node]bool{}
	for _, l := range b.Left {
		out[l.Branch] = true
	}
	for _, c := range b.Copies {
		if !c.Same() {
			out[c.branch] = true
		}
	}
	return out
}

// ByHost maps each paragraph to the text boxes it holds, in order.
func (b *TextBoxes) ByHost() map[*tree.Node][]*tree.Node {
	out := make(map[*tree.Node][]*tree.Node, len(b.List))
	for _, x := range b.List {
		if x.Host != nil {
			out[x.Host] = append(out[x.Host], x.Content)
		}
	}
	return out
}

// Paragraphs returns the paragraphs of the boxes read shows, box by box:
// one story of its own beside the document's others.
func (b *TextBoxes) Paragraphs() []Paragraph {
	var out []Paragraph
	for _, x := range b.List {
		out = append(out, ParagraphsIn(x.Content)...)
	}
	return out
}

// ShownParagraphs returns every w:p of the part in document order, nested
// ones included, but for those of the branches read does not show
// (IsCopy).
func (x *XML) ShownParagraphs() []*tree.Node {
	r := x.Root()
	if r == nil {
		return nil
	}
	b := FindTextBoxes(r)
	var out []*tree.Node
	r.Walk(func(n *tree.Node) bool {
		if b.hidden[n] {
			return false
		}
		if IsW(n, "p") {
			out = append(out, n)
		}
		return true
	})
	return out
}

// ShownBoxBranch returns the branch of the mc:AlternateContent ac whose
// text boxes read shows: its first branch that holds one. It is nil when
// none does or ac is not inside a run (its effective branch is then
// content of the story around it, AlternateContentBranch).
func ShownBoxBranch(ac *tree.Node) *tree.Node {
	if !IsLocal(ac, "AlternateContent") {
		return nil
	}
	inRun := false
	for a := ac.Parent(); ; a = a.Parent() {
		if a == nil || IsW(a, "txbxContent") {
			return nil
		}
		if IsW(a, "p") {
			break
		}
		inRun = inRun || IsW(a, "r")
	}
	if !inRun {
		return nil
	}
	for br := range ac.ChildrenSeq() {
		if isBranch(br) && holds(br, "txbxContent") {
			return br
		}
	}
	return nil
}

// holds reports whether an element of the w namespace named one of locals
// lies under n.
func holds(n *tree.Node, locals ...string) bool {
	found := false
	n.Walk(func(c *tree.Node) bool {
		found = found || slices.ContainsFunc(locals, func(l string) bool { return IsW(c, l) })
		return !found
	})
	return found
}

// NestedBranch returns the branch of the mc:AlternateContent ac whose
// nested story a walk of the document enters: the one whose text boxes
// read shows, else the effective branch.
func NestedBranch(ac *tree.Node) *tree.Node {
	if b := ShownBoxBranch(ac); b != nil {
		return b
	}
	return AlternateContentBranch(ac)
}

// Same reports whether the stored copy reads as the shown boxes do: as
// many boxes, with the same text in each paragraph and the same of it
// deleted.
func (c BoxCopy) Same() bool {
	return len(c.Shown) == len(c.Other) && slices.Equal(boxReads(c.Shown), boxReads(c.Other))
}

// boxReads returns, box by box, the text of each paragraph of boxes and
// of the boxes inside them, its deleted text marked.
func boxReads(boxes []*tree.Node) []string {
	var all []*tree.Node
	for _, x := range boxes {
		all = append(all, x)
		for _, in := range FindTextBoxes(x).List {
			all = append(all, in.Content)
		}
	}
	var out []string
	for _, x := range all {
		for _, p := range ParagraphsIn(x) {
			var b strings.Builder
			for _, s := range BuildSegments(p.Node) {
				if s.Wrap == WrapDel {
					b.WriteByte(0)
				}
				b.WriteString(s.Text)
			}
			out = append(out, b.String())
		}
		out = append(out, "\x00box")
	}
	return out
}
