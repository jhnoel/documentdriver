package view

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Which table cells read shows. read renders a vertically merged
// continuation cell (w:vMerge without restart) under a restart cell
// above it as part of that cell's rowspan, so neither the continuation
// cell nor its paragraphs appear in the markup; in the final and
// original views a row the view removes is left out with its cells.
// renderTable, find and apply's paragraph resolution all judge this
// through hiddenCells, so find lists and apply accepts exactly the
// paragraphs read shows (R3). In the final and original views read also
// renders from a settled copy of the main document (settleMain), so a
// paragraph a tracked change removes or joins into the next has no
// address there; Visibility from ForDocument judges by that copy. apply
// resolves addresses of the markup view, where neither applies.

// hiddenCells returns the cells (w:tc) of table t that read leaves out
// in view v: the continuation cells a rowspan above covers, and, outside
// markup, the cells of rows the view removes. It walks rows the way
// renderTable does.
func hiddenCells(t *tree.Node, v View) map[*tree.Node]bool {
	rowNodes, rows := shownRows(t)
	hidden := map[*tree.Node]bool{}
	covered := map[uint32]uint32{}
	type run struct{ col, left uint32 }
	for ri, row := range rows {
		if v != Markup && model.RowGoes(rowNodes[ri], v == Final) {
			for _, cell := range row {
				hidden[cell.node] = true
			}
			continue
		}
		var pending []run
		for _, cell := range row {
			if cell.cont && covered[cell.gridStart] > 0 {
				hidden[cell.node] = true
				continue
			}
			if cell.restart {
				if span := rowspanOf(rows, ri, cell.gridStart); span > 1 {
					pending = append(pending, run{cell.gridStart, span - 1})
				}
			}
		}
		for col, left := range covered {
			if left <= 1 {
				delete(covered, col)
			} else {
				covered[col] = left - 1
			}
		}
		for _, p := range pending {
			covered[p.col] = p.left
		}
	}
	return hidden
}

// Visibility answers, for one view, whether read shows a paragraph with
// its own address, and what read renders under that address. It caches
// what it judges (each table's hidden cells, each block list's groups),
// so one Visibility serves a whole listing; it must not outlive an edit
// to what it has judged.
type Visibility struct {
	view   View
	tables map[*tree.Node]map[*tree.Node]bool
	// branches are the shown branches (model.ShownBoxBranch) of the
	// alternate content judged so far.
	branches map[*tree.Node]*tree.Node
	// blocks are the block lists (keyed by their container) laid out for
	// an unsettled render (blockStep).
	blocks map[*tree.Node]blockLayout
	// main is the root of the main document whose paragraphs kept
	// judges; nil when read renders the view unsettled.
	main *tree.Node
	// settled is the settled copy of the main document read renders the
	// view from; nil when it renders unsettled.
	settled *model.XML
	// kept maps each main-document paragraph whose address the settled
	// render of the view shows to what it renders there (ForDocument).
	kept map[*tree.Node]Rendering
}

// Rendering is what read renders under one paragraph's address in a
// view: Node is the paragraph whose text the render shows (a paragraph
// of the settled copy in the final and original views, else the
// addressed paragraph), and Parts are the paragraphs of the document, in
// order, whose content the view shows there: the addressed paragraph
// alone, unless the view joins others into it (their paragraph marks are
// tracked deletions in the final view, insertions in the original view).
// Joined is true when Node is the addressed paragraph's group (Parts
// rendered one after the other) rather than one paragraph.
type Rendering struct {
	Node   *tree.Node
	Parts  []*tree.Node
	Joined bool
}

// blockLayout is one block list laid out for an unsettled render: the
// paragraphs it leaves out and the paragraph groups it shows, keyed by
// their last paragraph (blockStep).
type blockLayout struct {
	hidden map[*tree.Node]bool
	groups map[*tree.Node][]*tree.Node
}

// NewVisibility returns a Visibility for view v that judges a paragraph
// by the unsettled rules alone: the tables (hiddenCells) and, outside
// markup, the block lists (blockStep). In the markup view this is what
// read shows; ForDocument is exact in every view.
func NewVisibility(v View) *Visibility {
	return &Visibility{view: v, tables: map[*tree.Node]map[*tree.Node]bool{}, branches: map[*tree.Node]*tree.Node{}, blocks: map[*tree.Node]blockLayout{}}
}

// ForDocument returns the Visibility of read's render of d in view v.
// read renders the final and original views from a settled copy of the
// main document (renderSettled); a main-document paragraph is then shown
// when the copy keeps a paragraph carrying its address outside a cell
// the copy's tables hide, and that copy paragraph is what read renders
// under it. A paragraph a tracked change removes, or joins into the next
// by removing its mark, is not shown under its own address. Other
// stories, and every story when no copy can be settled, are judged by
// NewVisibility's rules, which are how read renders them.
func ForDocument(d *model.Document, v View) (*Visibility, error) {
	s := NewVisibility(v)
	if v == Markup {
		return s, nil
	}
	sm, ok, err := settleMain(d, v)
	if err != nil {
		return nil, err
	}
	if !ok {
		return s, nil
	}
	copyShown := NewVisibility(v)
	s.main = d.XML.Root()
	s.settled = sm.cp
	s.kept = map[*tree.Node]Rendering{}
	for _, c := range sm.cp.AllParagraphs() {
		if o, ok := sm.orig[c]; ok && copyShown.Shown(c) {
			s.kept[o] = Rendering{Node: c, Parts: sm.parts[c]}
		}
	}
	return s, nil
}

// Settled returns the settled copy of the main document that read renders
// the view from (ForDocument), or nil when read renders the view from the
// document itself. Its sections name the headers and footers the view
// shows, and its note references the notes.
func (s *Visibility) Settled() *model.XML { return s.settled }

// Shown reports whether read shows paragraph p, with its own address,
// in the view (Rendered).
func (s *Visibility) Shown(p *tree.Node) bool {
	_, ok := s.Rendered(p)
	return ok
}

// Rendered reports whether read shows paragraph p, with its own address,
// in the view, and what it renders there. For a main-document paragraph
// of a settled view, the settled copy decides (ForDocument). Otherwise p
// is not shown when it lies, at any depth, inside a cell hiddenCells
// leaves out of its table or in a branch read leaves out (LeftOut), or, outside markup, when its block list joins
// it into the next paragraph or drops it (blockStep); a shown paragraph
// renders as its group, the paragraphs joined into it and itself.
func (s *Visibility) Rendered(p *tree.Node) (Rendering, bool) {
	if s.kept != nil && s.inMain(p) {
		r, ok := s.kept[p]
		return r, ok
	}
	own := Rendering{Node: p, Parts: []*tree.Node{p}}
	if s.LeftOut(p) {
		return Rendering{}, false
	}
	for n := p.Parent(); n != nil; n = n.Parent() {
		if !model.IsW(n, "tc") {
			continue
		}
		t := n.Parent()
		for t != nil && !model.IsW(t, "tbl") {
			t = t.Parent()
		}
		if t == nil {
			continue
		}
		hidden, ok := s.tables[t]
		if !ok {
			hidden = hiddenCells(t, s.view)
			s.tables[t] = hidden
		}
		if hidden[n] {
			return Rendering{}, false
		}
	}
	if s.view == Markup {
		return own, true
	}
	c := blockContainer(p)
	if c == nil {
		return own, true
	}
	layout, ok := s.blocks[c]
	if !ok {
		layout = blockLayout{hidden: map[*tree.Node]bool{}, groups: map[*tree.Node][]*tree.Node{}}
		if model.IsW(c, "body") {
			for _, list := range partitionSections(c) {
				layoutBlocks(list, s.view, layout)
			}
		} else {
			layoutBlocks(effectiveBlockChildren(c), s.view, layout)
		}
		s.blocks[c] = layout
	}
	if layout.hidden[p] {
		return Rendering{}, false
	}
	if g, ok := layout.groups[p]; ok {
		return Rendering{Node: p, Parts: g, Joined: true}, true
	}
	return own, true
}

// Copy reports whether paragraph p is in a stored copy of a text box
// (model.TextBoxes), which has no address of its own.
func (s *Visibility) Copy(p *tree.Node) bool {
	for c, n := p, p.Parent(); n != nil; c, n = n, n.Parent() {
		if !model.IsLocal(n, "AlternateContent") {
			continue
		}
		b, ok := s.branches[n]
		if !ok {
			b = model.ShownBoxBranch(n)
			s.branches[n] = b
		}
		if b != nil && b != c {
			return true
		}
	}
	return false
}

// LeftOut reports whether paragraph p is in a branch of an
// mc:AlternateContent read leaves out: a stored copy of a text box
// (Copy), or, outside a run, a branch other than the effective one.
func (s *Visibility) LeftOut(p *tree.Node) bool {
	if s.Copy(p) {
		return true
	}
	for c, n := p, p.Parent(); n != nil; c, n = n, n.Parent() {
		if model.IsLocal(n, "AlternateContent") && s.branches[n] == nil && model.AlternateContentBranch(n) != c {
			return true
		}
	}
	return false
}

// inMain reports whether p lies in the main document s.kept judges.
func (s *Visibility) inMain(p *tree.Node) bool {
	for n := p; n != nil; n = n.Parent() {
		if n == s.main {
			return true
		}
	}
	return false
}

// blockContainer returns the element whose block list (effectiveStoryChildren)
// holds paragraph p: its nearest ancestor that is not a content control,
// custom XML or alternate content wrapper, or nil.
func blockContainer(p *tree.Node) *tree.Node {
	for n := p.Parent(); n != nil; n = n.Parent() {
		switch {
		case model.IsW(n, "sdt"), model.IsW(n, "sdtContent"), model.IsW(n, "customXml"),
			model.IsLocal(n, "AlternateContent"), model.IsLocal(n, "Choice"), model.IsLocal(n, "Fallback"):
			continue
		}
		return n
	}
	return nil
}

// layoutBlocks adds block list children, laid out for view v, to layout:
// a paragraph the view drops and every paragraph of a group but the last
// are hidden, and a group of more than one paragraph is recorded under
// its last (blockStep).
func layoutBlocks(children []*tree.Node, v View, layout blockLayout) {
	for i := 0; i < len(children); {
		kind, size := blockStep(children, i, v)
		switch kind {
		case blockVanished:
			layout.hidden[children[i]] = true
		case blockGroup:
			for _, p := range children[i : i+size-1] {
				layout.hidden[p] = true
			}
			if size > 1 {
				layout.groups[children[i+size-1]] = slices.Clip(children[i : i+size])
			}
		}
		i += size
	}
}
