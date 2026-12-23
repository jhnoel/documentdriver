package edit

import (
	"errors"
	"fmt"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/formula"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// ShapeIDsExhausted is a page that has no free shape ID for an op's
// new shapes (operation_failed, a limit of the document, not a tool
// fault): new IDs are above every ID the page holds or names (ruling
// D11), and a shape ID is an unsigned 32-bit number, so a page whose
// highest is 4294967295 has none, and one whose highest is near it has
// fewer than a copy of several shapes needs. No lower free ID is used
// instead: one may be what a reference of the document still names.
type ShapeIDsExhausted struct {
	// Page is the page's address ("page2").
	Page string
	// Highest is the page's highest shape ID, held or named, nested
	// shapes included.
	Highest uint32
	// Need is how many new IDs the op needs (1, or the shapes of a copy).
	Need int
	// By is the address of the shape that holds Highest or, when Named,
	// of the shape whose cell or Connect row names it ("page2/s5"); the
	// page's address when no shape does.
	By string
	// Named is set when no shape of the page holds Highest: a reference
	// names it.
	Named bool
}

// Error implements error.
func (e *ShapeIDsExhausted) Error() string { return "vsdx edit: " + e.Reason() }

// Reason returns the refusal's message: the page, its highest ID, and
// the shape that holds or names it.
func (e *ShapeIDsExhausted) Reason() string {
	verb := "held"
	if e.Named {
		verb = "named"
	}
	if e.Need > 1 && e.Highest < ^uint32(0) {
		return fmt.Sprintf("%s has no %d shape IDs above %d (%s by %s)", e.Page, e.Need, e.Highest, verb, e.By)
	}
	return fmt.Sprintf("%s has no shape ID above %d (%s by %s)", e.Page, e.Highest, verb, e.By)
}

// elemRefBy is the RefBy element of a Trigger: T names the kind of
// sheet that refers to the trigger's cell and ID its ID.
const elemRefBy = "RefBy"

// pageIDs is what the allocator knows of one page part's shape IDs
// over a transaction. It outlives the page's shape index, which writes
// that move or remove shapes drop: held never goes down, so an ID a
// shape of the page held earlier in the plan is never handed out
// again, and named is scanned once, from the page as the allocator
// first sees it.
type pageIDs struct {
	// held is the highest ID a shape of the page has held in the
	// transaction, and heldAny whether any has.
	held    uint32
	heldAny bool
	// scanned is set once named is known.
	scanned bool
	// named is the highest shape ID a reference of the page names
	// (a Connect row, a Sheet.N! formula reference, a RefBy of a
	// shape) or anything outside it (Workspace.namedOutside), namedAny whether any does, and namer the shape the
	// reference belongs to.
	named    uint32
	namedAny bool
	namer    shapeRef
}

// shapeRef is a shape by stored ID and duplicate number (the
// address's sN and its dup); ok is false when no shape is known.
type shapeRef struct {
	id  uint32
	dup int
	ok  bool
}

// pageIDsFor returns the ID record of page part, made on first use.
func (w *Workspace) pageIDsFor(part string) *pageIDs {
	if w.pageIDs == nil {
		w.pageIDs = map[string]*pageIDs{}
	}
	ids := w.pageIDs[part]
	if ids == nil {
		ids = &pageIDs{}
		w.pageIDs[part] = ids
	}
	return ids
}

// hold records that a shape of the page holds id.
func (ids *pageIDs) hold(id uint32) {
	if !ids.heldAny || id > ids.held {
		ids.held, ids.heldAny = id, true
	}
}

// name records that a reference of the page names id; namer gives the
// shape the reference belongs to, called only when id is a new
// highest.
func (ids *pageIDs) name(id uint32, namer func() shapeRef) {
	if !ids.namedAny || id > ids.named {
		ids.named, ids.namedAny, ids.namer = id, true, namer()
	}
}

// scanNames records in idx.ids every shape ID the page tree names:
// both ends of each Connect row, the Sheet.N! references of each
// cell formula (formula.MaxSheetRef, the scanner object.duplicate's
// renumbering uses), and each RefBy of a shape. A layer member names
// a layer index, not a shape, and a ThePage!, TheDoc! or name prefix
// names no shape ID.
func (idx *shapeIndex) scanNames() {
	ids := idx.ids
	idx.root.Walk(func(n *tree.Node) bool {
		if n.Kind() != tree.ElementNode || !vsd.IsMain(n.Space()) {
			return true
		}
		switch n.Local() {
		case vsd.ElemText:
			return false
		case vsd.ElemConnect:
			from, fromOK := connectID(n, "FromSheet")
			to, toOK := connectID(n, "ToSheet")
			if fromOK {
				ids.name(from, func() shapeRef { return shapeRef{id: to, dup: 1, ok: toOK} })
			}
			if toOK {
				ids.name(to, func() shapeRef { return shapeRef{id: from, dup: 1, ok: fromOK} })
			}
		case vsd.ElemCell:
			if f, ok := n.Attr("F"); ok {
				if id, ok := formula.MaxSheetRef(f); ok {
					ids.name(id, func() shapeRef { return idx.owner(n) })
				}
			}
		case elemRefBy:
			if t, _ := n.Attr("T"); t == "Shape" {
				raw, _ := n.Attr("ID")
				if u, err := strconv.ParseUint(raw, 10, 32); err == nil {
					ids.name(uint32(u), func() shapeRef { return idx.owner(n) })
				}
			}
		}
		return true
	})
	ids.scanned = true
}

// owner returns the shape n belongs to: its nearest Shape ancestor, by
// stored ID and duplicate number, or no shape.
func (idx *shapeIndex) owner(n *tree.Node) shapeRef {
	for p := n.Parent(); p != nil; p = p.Parent() {
		if !isElem(p, vsd.ElemShape) {
			continue
		}
		id, ok := shapeID(p)
		if !ok {
			return shapeRef{}
		}
		for i, s := range idx.byID[id] {
			if s == p {
				return shapeRef{id: id, dup: i + 1, ok: true}
			}
		}
		return shapeRef{id: id, dup: 1, ok: true}
	}
	return shapeRef{}
}

// nextShapeID is idx.next for the page of address a, whose index idx is,
// with the IDs the rest of the drawing names on it (namedOutside).
func (w *Workspace) nextShapeID(idx *shapeIndex, a vsd.Address, need int) (uint32, error) {
	if !idx.ids.scanned {
		idx.scanNames()
		if id, ok := w.namedOutside(a.Container); ok {
			idx.ids.name(id, func() shapeRef { return shapeRef{} })
		}
	}
	return idx.next(vsd.PageID(a.Container, a.PageDup), need)
}

// next returns the first of need new shape IDs of page (its address,
// for the refusal): one more than the highest ID the page holds or
// names, or has held earlier in the transaction (pageIDs), or 1 when
// there is none. It returns a *ShapeIDsExhausted when need IDs do not
// fit above the highest, past any ID a deleted shape holds.
func (idx *shapeIndex) next(page string, need int) (uint32, error) {
	ids := idx.ids
	if !ids.scanned {
		idx.scanNames()
	}
	top, have := ids.held, ids.heldAny
	named := ids.namedAny && (!have || ids.named > top)
	if named {
		top, have = ids.named, true
	}
	// A deleted shape holds no ID, but no new ID repeats one it holds
	// (hunt3 finding 1): the run steps past them (runAbove).
	id, err := runAbove(top, have, idx.deleted, need)
	if errors.Is(err, ErrIDSpace) {
		x := &ShapeIDsExhausted{Page: page, Highest: top, Need: need, By: vsd.ShapeID(page, top, 1), Named: named}
		if named {
			x.By = page
			if ids.namer.ok {
				x.By = vsd.ShapeID(page, ids.namer.id, ids.namer.dup)
			}
		}
		return 0, x
	}
	return id, err
}
