package revise

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// emptiedLinks removes the hyperlinks that held a settled content wrapper
// and now hold nothing but range markers (Options.DropEmptiedLinks), and
// the simple fields an accepted deletion left the same way, which would
// compute their result again: the markers move just before the element,
// which goes. One that was empty before settling, or that holds anything
// else, stays.
func (s *settler) emptiedLinks(*tree.Node) error {
	return dropEmptiedLinks(s.h, s.links)
}

// noteEmptied records the hyperlinks and simple fields that settled
// content wrapper w lies directly in, innermost first, for emptiedLinks:
// hyperlinks when Options.DropEmptiedLinks asks for it, simple fields when
// an accepted deletion takes their content.
func (s *settler) noteEmptied(w *tree.Node) {
	field := s.accept && model.IsRevDel(w)
	for a := w.Parent(); a != nil; a = a.Parent() {
		if !(s.dropLinks && model.IsW(a, "hyperlink") || field && model.IsW(a, "fldSimple")) {
			return
		}
		s.links = append(s.links, a)
	}
}

// dropEmptiedLinks removes each hyperlink or simple field of links (which
// held content that was deleted, settled or removed) that is still in its
// document and holds nothing but range markers (and a field's own data):
// the markers move just before it, in order, and it goes, through h. A
// link listed twice is handled once, and one inside another before it,
// which may hold nothing else.
func dropEmptiedLinks(h *edit.Handle, links []*tree.Node) error {
	depth := map[*tree.Node]int{}
	var inner []*tree.Node
	for _, hl := range links {
		if _, ok := depth[hl]; ok {
			continue
		}
		depth[hl] = 0
		for a := hl.Parent(); a != nil; a = a.Parent() {
			depth[hl]++
		}
		inner = append(inner, hl)
	}
	slices.SortStableFunc(inner, func(a, b *tree.Node) int { return depth[b] - depth[a] })
	for _, hl := range inner {
		if !attached(hl) {
			continue
		}
		var markers []*tree.Node
		empty := true
		for c := hl.FirstElement(); c != nil; c = model.NextElement(c) {
			if model.IsW(hl, "fldSimple") && model.IsW(c, "fldData") {
				continue
			}
			if !isRangeMarker(c) {
				empty = false
				break
			}
			markers = append(markers, c)
		}
		if !empty {
			continue
		}
		for _, m := range markers {
			if err := h.PutBefore(m, hl); err != nil {
				return wrap(err)
			}
		}
		if err := wrap(h.RemoveNode(hl)); err != nil {
			return err
		}
	}
	return nil
}

// noteLinks records the hyperlinks and simple fields n lies in, inside
// its paragraph, as links whose content the reviser deleted or removed (Finish drops those
// it leaves empty: rulings B8).
func (r *Reviser) noteLinks(h *edit.Handle, n *tree.Node) {
	for a := n.Parent(); a != nil && !model.IsW(a, "p"); a = a.Parent() {
		if model.IsW(a, "hyperlink") || model.IsW(a, "fldSimple") {
			r.links = append(r.links, shell{h, a})
		}
	}
}

// dropLinks removes the hyperlinks and simple fields noteLinks recorded that the operation
// left without content (only range markers, which stay in their place):
// in track mode those whose content was the author's own pending
// insertion, removed outright; in direct mode also those whose content
// Finish's acceptance removed. A link that still holds a tracked
// deletion is not empty, and one that was empty before was never
// recorded.
func (r *Reviser) dropLinks() error {
	byHandle := map[*edit.Handle][]*tree.Node{}
	var handles []*edit.Handle
	for _, l := range r.links {
		if _, ok := byHandle[l.h]; !ok {
			handles = append(handles, l.h)
		}
		byHandle[l.h] = append(byHandle[l.h], l.n)
	}
	for _, h := range handles {
		if err := dropEmptiedLinks(h, byHandle[h]); err != nil {
			return err
		}
	}
	return nil
}

// NoteLink records hyperlink hl, made by the operation through h (one
// half of a split hyperlink) beside content the reviser deleted, as a
// link noteLinks would record: Finish drops it if it leaves it empty.
func (r *Reviser) NoteLink(h *edit.Handle, hl *tree.Node) {
	r.links = append(r.links, shell{h, hl})
}
