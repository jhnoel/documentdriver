package edit

import (
	"bytes"
	"errors"
	"fmt"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Text restores (ruling A5, R2(b)): text.set of the html read showed
// for the input puts back the input's own Text and Character and
// Paragraph sections, byte for byte, instead of the canonical text
// XML. SetText records, before its first change to a shape of the
// input, the shape's text parts and where each stood; RestoreText puts
// copies of them back there.

// ErrNoInputText is returned by RestoreText for a shape whose input
// text parts were not recorded: the plan made the shape, or changed
// its text parts before its first SetText.
var ErrNoInputText = errors.New("vsdx edit: the shape's input text is not recorded")

// textOriginal is what one shape of the input held of its text before
// the plan's first SetText on it: its text parts (Character and
// Paragraph sections and Text, isTextPart) in document order, and for
// each the node that followed it and the node that preceded it (any
// kind, whitespace included; nil at either end).
type textOriginal struct {
	parts, next, prev []*tree.Node
}

// isTextPart reports whether e is one of the elements SetText
// replaces: a Character or Paragraph Section, or the Text.
func isTextPart(e *tree.Node) bool {
	if isElem(e, vsd.ElemText) {
		return true
	}
	if !isElem(e, vsd.ElemSection) {
		return false
	}
	n, _ := e.Attr("N")
	return n == vsd.SectionCharacter || n == vsd.SectionParagraph
}

// noteText records the text parts of shape node of part before the
// plan's first SetText on it, when node is of the input and each of
// its text parts is the input's, unchanged. Later calls change
// nothing.
func (w *Workspace) noteText(part string, node *tree.Node) {
	if _, done := w.texts[node]; done {
		return
	}
	if w.texts == nil {
		w.texts = map[*tree.Node]*textOriginal{}
	}
	w.texts[node] = nil
	d, err := w.core.Tree(part)
	if err != nil || w.core.Created(node) {
		return
	}
	if _, _, ok := node.SpanIn(d); !ok {
		return
	}
	rec := &textOriginal{}
	for c := node.FirstChild(); c != nil; c = c.NextSibling() {
		if c.Kind() != tree.ElementNode || !isTextPart(c) {
			continue
		}
		if _, _, ok := c.SpanIn(d); !ok || c.Modified() {
			return
		}
		rec.parts = append(rec.parts, c)
		rec.next = append(rec.next, c.NextSibling())
		rec.prev = append(rec.prev, c.PrevSibling())
	}
	w.texts[node] = rec
}

// InputShape returns the shape at shape as the input stored it, without
// the shapes in it (InputSheet), and false when the plan made the shape. A missing shape is an ErrNotFound error.
func (w *Workspace) InputShape(shape string) (*tree.Node, bool, error) {
	part, node, err := w.shapeForProp(shape)
	if err != nil {
		return nil, false, err
	}
	return w.InputSheet(part, node)
}

// InputSheet returns the shape or page sheet el of part as the input
// stored it: an element parsed from its input bytes, detached, and
// false when the plan made it or it is not of the input. The shapes a
// group still holds are left out: parsed with every group above them,
// they would cost a page of nested groups its depth over.
func (w *Workspace) InputSheet(part string, el *tree.Node) (*tree.Node, bool, error) {
	if w.core.Created(el) {
		return nil, false, nil
	}
	h := w.core.Peek(part, "input", []*tree.Node{el})
	b, ok := h.Original(el)
	if !ok {
		return nil, false, nil
	}
	nodes, err := w.core.Parse(el.Parent(), w.withoutShapes(part, el, b), nil)
	if err != nil {
		return nil, false, fmt.Errorf("vsdx edit: %s: its input bytes do not parse: %w", el.Local(), err)
	}
	if len(nodes) != 1 || nodes[0].Local() != el.Local() {
		return nil, false, fmt.Errorf("vsdx edit: %s: its input bytes are not one element", el.Local())
	}
	return nodes[0], true, nil
}

// withoutShapes returns b, the input bytes of el, without the Shapes
// elements of the input that el still holds.
func (w *Workspace) withoutShapes(part string, el *tree.Node, b string) []byte {
	d, err := w.core.Tree(part)
	if err != nil {
		return []byte(b)
	}
	start, _, ok := el.SpanIn(d)
	if !ok {
		return []byte(b)
	}
	var kept []byte
	from := 0
	for c := range el.ElementsSeq() {
		if !isElem(c, vsd.ElemShapes) {
			continue
		}
		s, e, ok := c.SpanIn(d)
		// One the plan moved here from elsewhere is not in b.
		if !ok || s-start < from || e-start > len(b) {
			continue
		}
		kept = append(kept, b[from:s-start]...)
		from = e - start
	}
	return append(kept, b[from:]...)
}

// RestoreText puts back the input's text parts of the shape at shape
// (the Character and Paragraph sections and the Text SetText records
// before its first change): it removes the shape's text parts now, and
// inserts a copy of each input part, made from its input bytes, where
// the input had it: before the node that followed it, else after the
// node that preceded it, else at the end of its slot. With nothing else
// of the shape changed, the shape reads byte for byte as the input's.
// It fails with ErrNoInputText when the shape's input text was not
// recorded (SetText never ran on it, or could not record it).
func (w *Workspace) RestoreText(shape string) error {
	part, node, err := w.shapeForProp(shape)
	if err != nil {
		return err
	}
	rec := w.texts[node]
	if rec == nil {
		return fmt.Errorf("%w: %s", ErrNoInputText, shape)
	}
	h := w.core.Target(part, shape, []*tree.Node{node})
	if err := h.RemoveChildren(core.Path{}, isTextPart); err != nil {
		return err
	}
	copies := make(map[*tree.Node]*tree.Node, len(rec.parts))
	for i := len(rec.parts) - 1; i >= 0; i-- {
		orig := rec.parts[i]
		b, ok := h.Original(orig)
		if !ok {
			return fmt.Errorf("%w: %s", ErrNoInputText, shape)
		}
		nodes, err := w.core.Parse(node, []byte(b), nil)
		if err != nil || len(nodes) != 1 {
			return fmt.Errorf("vsdx edit: %s: restoring its text: %v", shape, err)
		}
		c := nodes[0]
		pos, err := w.textPos(node, rec, i, copies)
		if err != nil {
			return err
		}
		if err := w.core.Insert(part, pos, c, nil); err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
		w.core.RecordCopy(c, orig)
		copies[orig] = c
	}
	return nil
}

// textPos returns where the i-th input text part of rec goes back into
// shape node: before the node that followed it in the input (its copy,
// when that was a text part put back already), else just after the
// node that preceded it, when either is still in node, else at the end
// of its slot in child order.
func (w *Workspace) textPos(node *tree.Node, rec *textOriginal, i int, copies map[*tree.Node]*tree.Node) (core.Position, error) {
	if next := rec.next[i]; next != nil {
		if c, ok := copies[next]; ok {
			next = c
		}
		if next.Parent() == node {
			return core.Before(next), nil
		}
	}
	if prev := rec.prev[i]; prev != nil && prev.Parent() == node && !(prev.Kind() == tree.ElementNode && isTextPart(prev)) {
		return core.JustAfter(prev), nil
	}
	local := vsd.ElemSection
	if isElem(rec.parts[i], vsd.ElemText) {
		local = vsd.ElemText
	}
	pos, err := w.core.SlotEnd(node, "v:Shape", vsdxNS.Name(local), local == vsd.ElemText, nil, nil)
	if err != nil {
		return core.Position{}, fmt.Errorf("vsdx edit: %w", err)
	}
	return pos, nil
}

// ReplaceText replaces only a shape's own Text with text (one Text
// element), or puts text at the end of the Text slot when the shape
// has none (it showed its master's text); its Character and Paragraph
// sections stay where and as they are stored. It records the shape's
// input text parts first, as SetText does, so RestoreText can put them
// back. text.replace writes through it: the replace changes nothing
// but the text.
func (w *Workspace) ReplaceText(shape string, text []byte) error {
	part, shapeNode, err := w.textShape(shape)
	if err != nil {
		return err
	}
	textNode, err := w.parseText(shapeNode, text)
	if err != nil {
		return err
	}
	if textNode == nil {
		return errors.New("vsdx edit: ReplaceText needs a Text element")
	}
	w.noteText(part, shapeNode)
	return w.putText(part, w.core.Target(part, shape, []*tree.Node{shapeNode}), shapeNode, textNode)
}

// InputTextShape is InputShape for text.replace: it finds the shape
// through the page's shape index, the lookup SetText and ReplaceText
// use, so a page-wide replace looks each shape up in constant time.
func (w *Workspace) InputTextShape(shape string) (*tree.Node, bool, error) {
	part, node, err := w.textShape(shape)
	if err != nil {
		return nil, false, err
	}
	return w.InputSheet(part, node)
}

// textShape returns the part and the node of the page shape at shape
// (a shape address, not a master's), through the page's shape index;
// a missing shape is an ErrNotFound error.
func (w *Workspace) textShape(shape string) (string, *tree.Node, error) {
	a, err := vsd.Parse(shape)
	if err != nil {
		return "", nil, fmt.Errorf("vsdx edit: %w", err)
	}
	if a.Kind != vsd.KindShape || a.InMaster {
		return "", nil, fmt.Errorf("vsdx edit: %s: want a shape address (page0/s5)", shape)
	}
	page := vsd.Address{Kind: vsd.KindPage, Container: a.Container, PageDup: a.PageDup}
	_, part, d, err := w.pageTree(page)
	if err != nil {
		return "", nil, err
	}
	shapeNode := w.shapeIndexFor(part, d.Root()).find(a.Shape, a.Dup)
	if shapeNode == nil {
		return "", nil, fmt.Errorf("%w: %s", ErrNotFound, shape)
	}
	return part, shapeNode, nil
}

// parseText parses text, in the scope of shapeNode, as the one Text
// element it must be, new (Parse) or with the names of a stored one; empty text (after whitespace) is nil.
func (w *Workspace) parseText(shapeNode *tree.Node, text []byte) (*tree.Node, error) {
	if len(bytes.TrimSpace(text)) == 0 {
		return nil, nil
	}
	parsed, err := w.core.Parse(shapeNode, text, nil)
	if err == nil && len(parsed) == 1 && !isElem(parsed[0], vsd.ElemText) {
		parsed, err = w.Parse(shapeNode, text) // a new element, not stored bytes
	}
	if err != nil {
		return nil, fmt.Errorf("vsdx edit: text: %w", err)
	}
	if len(parsed) != 1 || parsed[0].Kind() != tree.ElementNode || !isElem(parsed[0], vsd.ElemText) {
		return nil, errors.New("vsdx edit: text fragment is not a single Text element")
	}
	return parsed[0], nil
}

// putText makes textNode the Text of shapeNode in part through h: it
// replaces the shape's Text in place, puts textNode at the end of the
// Text slot when the shape has none, and removes the shape's Text
// when textNode is nil.
func (w *Workspace) putText(part string, h *core.Handle, shapeNode, textNode *tree.Node) error {
	old := child(shapeNode, vsd.ElemText)
	switch {
	case old != nil && textNode == nil:
		return h.Remove(core.Path{vsdxNS.Name(vsd.ElemText)})
	case old != nil:
		return h.ReplaceWith(old, textNode)
	case textNode != nil:
		pos, err := w.core.SlotEnd(shapeNode, "v:Shape", vsdxNS.Name(vsd.ElemText), true, nil, nil)
		if err != nil {
			return err
		}
		return w.core.Insert(part, pos, textNode, nil)
	}
	return nil
}
