package edit

import (
	"errors"
	"fmt"
	"maps"
	"strconv"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/formula"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// The elements outside the page parts that name a page, or a shape of a
// page, by ID.
const (
	elemCommentEntry    = "CommentEntry"
	elemRowMap          = "RowMap"
	elemRefreshConflict = "RefreshConflict"
	elemIssue           = "Issue"
	elemIssueTarget     = "IssueTarget"
	elemWindow          = "Window"
	elemPublishedPage   = "PublishedPage"
)

// idRefRoots are the root elements of the parts that hold them: the
// document part, pages.xml, and the comments, windows, validation and
// data recordsets parts the document part relates.
var idRefRoots = map[string]bool{
	vsd.ElemVisioDocument: true, vsd.ElemPages: true, vsd.ElemComments: true,
	"Windows": true, "Validation": true, "DataRecordSets": true,
}

// noID is the ID that stands for no page or no shape (the target of a
// validation issue about the whole page or drawing).
const noID = ^uint32(0)

// idRef is what an element names by ID: a page, and a shape of it
// unless shape is noID.
type idRef struct{ page, shape uint32 }

// idRefOf returns the page and shape Visio element n names by ID. on is
// the ID of the Page element n is in, noID outside one: the page of the
// shapes a page sheet's RefBy elements name.
func idRefOf(n *tree.Node, on uint32) (idRef, bool) {
	id := func(name string) uint32 {
		if v, ok := connectID(n, name); ok {
			return v
		}
		return noID
	}
	r := idRef{noID, noID}
	switch n.Local() {
	case elemCommentEntry, elemRowMap, elemRefreshConflict, elemIssueTarget:
		r = idRef{id("PageID"), id("ShapeID")}
	case elemWindow:
		if t, ok := n.Attr("ContainerType"); !ok || t == vsd.ElemPage {
			r = idRef{id("Page"), id("Sheet")}
		}
	case elemPublishedPage:
		r.page = id("ID")
	case elemRefBy:
		switch t, _ := n.Attr("T"); t {
		case vsd.ElemPage:
			r.page = id("ID")
		case vsd.ElemShape:
			r = idRef{on, id("ID")}
		}
	}
	return r, r.page != noID
}

// idRefScan is a tree.Visitor that reports the ID references of a part
// with a root of idRefRoots, and stops at another root.
type idRefScan struct {
	visit func(local string, r idRef)
	ns    tree.NSStack
	depth int
	on    uint32
}

// errNoIDRefs stops the scan of a part that holds no ID references.
var errNoIDRefs = errors.New("vsdx edit: no ID references")

// Start reports element n when it names a page.
func (s *idRefScan) Start(n *tree.Node) error {
	s.ns.Push(n)
	s.depth++
	main := vsd.IsMain(s.ns.Space(n))
	if s.depth == 1 {
		s.on = noID
		if !main || !idRefRoots[n.Local()] {
			return errNoIDRefs
		}
	}
	if !main {
		return nil
	}
	if n.Local() == vsd.ElemPage {
		if id, ok := shapeID(n); ok {
			s.on = id
		}
	}
	if r, ok := idRefOf(n, s.on); ok {
		s.visit(n.Local(), r)
	}
	return nil
}

// End closes the innermost element.
func (s *idRefScan) End(*tree.Node) error { s.ns.Pop(); s.depth--; return nil }

// Leaf ignores text and markup outside elements.
func (s *idRefScan) Leaf(*tree.Node) error { return nil }

// idRefParts returns the parts that may hold ID references: the document
// part and the XML parts it relates, masters.xml excepted by its root.
func (w *Workspace) idRefParts() []string {
	parts := []string{w.doc.Part}
	rels, err := w.pkg.Rels(w.doc.Part)
	if err != nil {
		return parts
	}
	seen := map[string]bool{w.doc.Part: true}
	for _, rel := range rels.All() {
		if rel.External() {
			continue
		}
		if part, err := rels.TargetPart(rel); err == nil && !seen[part] && w.pkg.Has(part) && w.pkg.IsXML(part) {
			seen[part] = true
			parts = append(parts, part)
		}
	}
	return parts
}

// idRefs is what the drawing names by ID outside its page parts, read
// once in a transaction: no operation adds such a reference, and
// dropIDRefs takes out what it removes.
type idRefs struct {
	// pages and shapes are the pages named and the shapes named on them,
	// comments the shapes a comment is on.
	pages    map[uint32]bool
	shapes   map[idRef]bool
	comments map[idRef]bool
	// parts are the parts that name any.
	parts []string
}

// namedByID returns the drawing's ID references.
func (w *Workspace) namedByID() *idRefs {
	if w.byID != nil {
		return w.byID
	}
	x := &idRefs{pages: map[uint32]bool{}, shapes: map[idRef]bool{}, comments: map[idRef]bool{}}
	w.byID = x
	for _, part := range w.idRefParts() {
		found := false
		w.scanPart(part, &idRefScan{visit: func(local string, r idRef) {
			found = true
			x.pages[r.page] = true
			if r.shape == noID {
				return
			}
			x.shapes[r] = true
			if local == elemCommentEntry {
				x.comments[r] = true
			}
		}})
		if found {
			x.parts = append(x.parts, part)
		}
	}
	return x
}

// highestPageNamed returns the highest page ID something names by ID.
func (w *Workspace) highestPageNamed() (uint32, bool) {
	top, ok := uint32(0), false
	for page := range w.namedByID().pages {
		top, ok = max(top, page), true
	}
	return top, ok
}

// namedOutside returns the highest shape ID of page id that something
// outside its page part names: a comment, a data link, a validation
// issue, a window, the page's own sheet, or a formula or hyperlink that
// names the page. The drawing is read for it once.
func (w *Workspace) namedOutside(id uint32) (uint32, bool) {
	if w.outside == nil {
		w.outside = map[uint32]uint32{}
		note := func(page, shape uint32) {
			if top, ok := w.outside[page]; !ok || shape > top {
				w.outside[page] = shape
			}
		}
		for r := range w.namedByID().shapes {
			note(r.page, r.shape)
		}
		names := w.pageNamesNow()
		w.scanCells(func(c cellRef) {
			for _, r := range c.named() {
				page, sheet := c.pageID, r.Sheet
				if r.Page != "" {
					i, s, ok := names.find(r)
					if !ok {
						continue
					}
					page, sheet = w.doc.Pages[i].ID, s
				} else if c.page == "" || c.page == c.part {
					continue // a master's, or one scanNames reads
				}
				if shape, ok := formula.SheetID(sheet); ok {
					note(page, shape)
				}
			}
		})
	}
	top, ok := w.outside[id]
	return top, ok
}

// dropIDRefs removes what names a deleted shape of page (one shapes
// holds), or the deleted page when shapes is nil, by ID: its comments,
// its data links, the validation issues about it, a page sheet's note of
// what refers to it (RefBy) and its place among the published pages. A
// window that shows it shows the page itself, or the first page left.
func (w *Workspace) dropIDRefs(page uint32, shapes map[uint32]bool) error {
	x := w.namedByID()
	hit := shapes == nil && x.pages[page]
	for id := range shapes {
		if r := (idRef{page, id}); x.shapes[r] {
			hit = true
			delete(x.shapes, r)
			delete(x.comments, r)
		}
	}
	if !hit {
		return nil
	}
	if shapes == nil {
		delete(x.pages, page)
		gone := func(r idRef, _ bool) bool { return r.page == page }
		maps.DeleteFunc(x.shapes, gone)
		maps.DeleteFunc(x.comments, gone)
	}
	for _, part := range x.parts {
		d, err := w.core.Tree(part)
		if err != nil {
			continue // it broke after a reference: left as it is
		}
		var found []*tree.Node
		on := noID
		d.Root().Walk(func(n *tree.Node) bool {
			if n.Kind() != tree.ElementNode || !vsd.IsMain(n.Space()) {
				return true
			}
			if n.Local() == vsd.ElemPage {
				if id, ok := shapeID(n); ok {
					on = id
				}
			}
			if r, ok := idRefOf(n, on); ok && r.page == page && (shapes == nil || r.shape != noID && shapes[r.shape]) {
				found = append(found, n)
			}
			return true
		})
		if len(found) == 0 {
			continue
		}
		h, err := w.core.Part(part)
		if err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
		for _, n := range found {
			if err := w.dropIDRef(h, n, shapes == nil); err != nil {
				return fmt.Errorf("vsdx edit: %s: %w", part, err)
			}
		}
	}
	return nil
}

// dropIDRef removes element n, which names a deleted shape or (page) a
// deleted page: an issue's target with its issue, and of a window only
// the attribute.
func (w *Workspace) dropIDRef(h *core.Handle, n *tree.Node, page bool) error {
	switch n.Local() {
	case elemIssueTarget:
		if isElem(n.Parent(), elemIssue) {
			n = n.Parent()
		}
	case elemWindow:
		if _, ok := n.Attr("Sheet"); ok {
			if err := h.RemoveNodeAttr(n, "Sheet"); err != nil {
				return err
			}
		}
		if !page {
			return nil
		}
		return h.SetNodeAttr(n, "Page", strconv.FormatUint(uint64(w.firstPage()), 10))
	}
	return h.RemoveNode(n)
}

// firstPage returns the ID of the drawing's first foreground page.
func (w *Workspace) firstPage() uint32 {
	for i := range w.doc.Pages {
		if !w.doc.Pages[i].Background {
			return w.doc.Pages[i].ID
		}
	}
	return w.doc.Pages[0].ID
}

// dropRefBys removes the RefBy elements of the page tree root that name
// a deleted shape: they record which shapes' formulas use a cell.
func (w *Workspace) dropRefBys(part string, root *tree.Node, shapes map[uint32]bool) error {
	var found []*tree.Node
	root.Walk(func(n *tree.Node) bool {
		if isElem(n, elemRefBy) {
			if r, ok := idRefOf(n, 0); ok && r.shape != noID && shapes[r.shape] {
				found = append(found, n)
			}
		}
		return !isElem(n, vsd.ElemText)
	})
	for _, n := range found {
		owner := n.Parent()
		for owner != nil && !isElem(owner, vsd.ElemShape) {
			owner = owner.Parent()
		}
		if owner == nil {
			continue
		}
		if err := w.core.Target(part, part, []*tree.Node{owner}).RemoveNode(n); err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
	}
	return nil
}
