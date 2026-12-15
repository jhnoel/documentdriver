package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// inputUnchanged reports whether paragraph p is an element of part as
// the plan opened it that no operation has changed yet: the only kind
// of paragraph whose input bytes a later restore can put back.
func (env *Env) inputUnchanged(part string, p *tree.Node) (bool, error) {
	doc, err := env.WS.Tree(part)
	if err != nil {
		return false, err
	}
	_, _, ok := p.SpanIn(doc)
	return ok && !p.Modified(), nil
}

// unsplit puts back the input's runs of the paragraph an earlier
// comment.add of the plan split for comment id (rulings R2: a comment
// added and deleted again writes nothing). It acts only when the
// paragraph, its markers gone, is exactly as the split left it, so that
// the split is the only change in it: each child the split made goes,
// and each input child it changed is restored to the input's bytes
// (core.Handle.Restore). A paragraph changed since, or a child holding a
// paragraph or table (a text box, whose paragraphs other operations
// address by node), is left as it is.
func (env *Env) unsplit(id string) error {
	s, ok := env.WS.TakeCommentSplit(id)
	if !ok {
		return nil
	}
	main, _, err := env.Main()
	if err != nil {
		return err
	}
	doc, err := env.WS.Tree(main)
	if err != nil {
		return err
	}
	p := s.Para
	if !attachedTo(doc, p) || string(p.Bytes()) != s.Split {
		return nil
	}
	var drop, restore []*tree.Node
	for c := range p.ElementsSeq() {
		switch {
		case env.WS.Core().Created(c):
			drop = append(drop, c)
		case c.Modified():
			restore = append(restore, c)
		default:
			continue
		}
		if holdsBlock(c) {
			return nil
		}
	}
	h := env.WS.Target(main, "the comment's paragraph", p)
	for _, c := range drop {
		if err := h.RemoveNode(c); err != nil {
			return err
		}
	}
	for _, c := range restore {
		if _, err := h.Restore(c); err != nil {
			return err
		}
	}
	return nil
}

// attachedTo reports whether n is in doc's tree.
func attachedTo(doc *tree.Document, n *tree.Node) bool {
	for ; n != nil; n = n.Parent() {
		if n == doc.Node() {
			return true
		}
	}
	return false
}

// holdsBlock reports whether element n holds a paragraph or a table.
func holdsBlock(n *tree.Node) bool {
	found := false
	n.Walk(func(e *tree.Node) bool {
		if model.IsW(e, "p") || model.IsW(e, "tbl") {
			found = true
		}
		return !found
	})
	return found
}
