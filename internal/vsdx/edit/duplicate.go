package edit

import (
	"errors"
	"fmt"
	"strconv"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/formula"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// ErrSharedID reports a shape of a copy whose stored ID another shape
// of the page also has: Sheet.N! references and Connect rows naming
// that ID are ambiguous, so the copy's could not be renumbered
// faithfully.
var ErrSharedID = errors.New("vsdx edit: another shape on the page has the same ID")

// ErrForeignRef reports a formula in a copy that names another sheet
// in a form other than Sheet.N!, ThePage! or TheDoc! (a shape by its
// name): it cannot be followed to a shape ID.
var ErrForeignRef = errors.New("vsdx edit: a formula names another shape by its name")

// ErrOutsideGlue reports glue from a copied shape to a shape outside
// the copy by a cell other than a connector's begin or end (a control
// handle glued to a shape): the copy could not drop it the way
// object.delete frees a connector end.
var ErrOutsideGlue = errors.New("vsdx edit: glued to a shape outside the copy by a cell other than a connector end")

// DuplicateShape copies the shape at shape, with every shape nested in
// it, onto the same page, just after the original in its container (in
// front of it in paint order, as pptx's object.duplicate places the
// copy), and returns the copies' addresses in document order (the
// copy of shape first). Every copied shape gets a new ID, the next
// free IDs of the page in document order, and a copied UniqueID gets
// guid(); every other attribute, cell, section and text is copied
// byte for byte (Master and MasterShape, styles, shape data,
// geometry, a picture's relationship id, so pictures share their
// media). Inside the copy, the Sheet.N! references of every formula
// whose N is a copied shape name its copy (formula.RenumberSheets);
// references to shapes outside the copy are kept. Connect rows
// between two copied shapes are copied with both ends renumbered;
// glue from a copied connector end to a shape outside the copy (or to
// a missing shape) is not copied, and that end of the copy is freed as
// object.delete frees a survivor's end: its glue formulas go and its
// values stay. Rows glued to the original from outside are not
// copied. Refused, changing nothing: a copied ID another shape of the
// page shares (ErrSharedID), a formula naming a shape by name
// (ErrForeignRef), outside glue from a cell other than an end
// (ErrOutsideGlue). A missing shape is ErrNotFound.
func (w *Workspace) DuplicateShape(shape string, guid func() string) ([]string, error) {
	a, err := vsd.Parse(shape)
	if err != nil {
		return nil, fmt.Errorf("vsdx edit: %w", err)
	}
	if a.Kind != vsd.KindShape || a.InMaster {
		return nil, fmt.Errorf("vsdx edit: %s: want a page shape address (page0/s5)", shape)
	}
	page := vsd.Address{Kind: vsd.KindPage, Container: a.Container, PageDup: a.PageDup}
	_, part, d, err := w.pageTree(page)
	if err != nil {
		return nil, err
	}
	root := d.Root()
	idx := w.shapeIndexFor(part, root)
	node := idx.find(a.Shape, a.Dup)
	if node == nil {
		return nil, fmt.Errorf("%w: %s", ErrNotFound, shape)
	}
	container := node.Parent()
	if container == nil {
		return nil, fmt.Errorf("vsdx edit: %s has no container", shape)
	}
	pageAddr := vsd.PageID(a.Container, a.PageDup)
	orig := shapesOf(node)
	next, err := w.nextShapeID(idx, a, len(orig))
	if err != nil {
		return nil, err
	}
	ids := make(map[uint32]uint32, len(orig))
	for k, n := range orig {
		id, ok := shapeID(n)
		if !ok {
			return nil, fmt.Errorf("vsdx edit: a shape in %s has no readable ID", shape)
		}
		if len(idx.byID[id]) != 1 {
			return nil, fmt.Errorf("%w: %s", ErrSharedID, vsd.ShapeID(pageAddr, id, 1))
		}
		ids[id] = next + uint32(k)
	}
	cp, err := w.core.Copy(node)
	if err != nil {
		return nil, fmt.Errorf("vsdx edit: %w", err)
	}
	copies := shapesOf(cp)
	if len(copies) != len(orig) {
		return nil, errors.New("vsdx edit: the copy does not match the original")
	}
	var set []core.NodeAttr
	var addrs []string
	copyOf := map[uint32]*tree.Node{}
	for k, c := range copies {
		old, _ := shapeID(orig[k])
		nid := ids[old]
		copyOf[old] = c
		set = append(set, core.NodeAttr{Node: c, Name: "ID", Value: strconv.FormatUint(uint64(nid), 10)})
		if _, ok := c.Attr("UniqueID"); ok {
			set = append(set, core.NodeAttr{Node: c, Name: "UniqueID", Value: guid()})
		}
		addrs = append(addrs, vsd.ShapeID(pageAddr, nid, 1))
	}
	var walkErr error
	cp.Walk(func(n *tree.Node) bool {
		if walkErr != nil {
			return false
		}
		if !isElem(n, vsd.ElemCell) {
			return true
		}
		f, ok := n.Attr("F")
		if !ok {
			return false
		}
		out, changed, foreign := formula.RenumberSheets(f, ids)
		if foreign != "" {
			cellName, _ := n.Attr("N")
			walkErr = fmt.Errorf("%w: %s F=%s (%s)", ErrForeignRef, cellName, f, foreign)
			return false
		}
		if changed {
			set = append(set, core.NodeAttr{Node: n, Name: "F", Value: out})
		}
		return false
	})
	if walkErr != nil {
		return nil, walkErr
	}
	inner, frees, outside, err := duplicateConnects(root, ids, copyOf)
	if err != nil {
		return nil, err
	}
	prevLast := idx.lasts[container]
	if err := w.core.Insert(part, core.JustAfter(node), cp, set); err != nil {
		return nil, err
	}
	idx.addTree(cp)
	if prevLast != node {
		// The copy stands just after the original: it is the last
		// shape of the container only when the original was.
		idx.lasts[container] = prevLast
	}
	if len(inner) > 0 {
		if err := w.insertConnectCopies(part, inner, ids); err != nil {
			return nil, err
		}
	}
	if err := w.freeEnds(part, pageAddr, frees, outside); err != nil {
		return nil, err
	}
	return addrs, nil
}

// shapesOf returns the Shape elements of the subtree at n (n first),
// in document order, leaving out deleted shapes (vsd.Deleted) and
// their subtrees: a copy keeps those as they are.
func shapesOf(n *tree.Node) []*tree.Node {
	var out []*tree.Node
	n.Walk(func(e *tree.Node) bool {
		if isElem(e, vsd.ElemShape) {
			if vsd.Deleted(e) {
				return false
			}
			out = append(out, e)
		}
		return true
	})
	return out
}

// duplicateConnects sorts the page's Connect rows for a copy whose
// shapes' old IDs map to new ones by ids (copyOf the copied Shape of
// each old ID): inner are the rows whose FromSheet and ToSheet are
// both copied, to be copied renumbered; frees the copied connector
// ends glued outside the copy (or to a missing shape), to be freed,
// and outside the IDs those ends were glued to. A row from a copied
// shape to outside the copy by a cell other than BeginX or EndX is
// ErrOutsideGlue. Rows from outside the copy are not the copy's.
func duplicateConnects(root *tree.Node, ids map[uint32]uint32, copyOf map[uint32]*tree.Node) ([]*tree.Node, []freeEnd, map[uint32]bool, error) {
	var inner []*tree.Node
	var frees []freeEnd
	seen := map[freeEnd]bool{}
	outside := map[uint32]bool{}
	for cs := range root.ElementsSeq() {
		if !isElem(cs, vsd.ElemConnects) {
			continue
		}
		for c := range cs.ElementsSeq() {
			if !isElem(c, vsd.ElemConnect) {
				continue
			}
			from, fromOK := connectID(c, "FromSheet")
			if !fromOK {
				continue
			}
			if _, copied := ids[from]; !copied {
				continue
			}
			to, toOK := connectID(c, "ToSheet")
			if _, copied := ids[to]; toOK && copied {
				inner = append(inner, c)
				continue
			}
			fromCell, _ := c.Attr("FromCell")
			if fromCell != vsd.FromCellBegin && fromCell != vsd.FromCellEnd {
				return nil, nil, nil, fmt.Errorf("%w: Connect FromSheet %d FromCell %s ToSheet %d", ErrOutsideGlue, from, fromCell, to)
			}
			if toOK {
				outside[to] = true
			}
			fe := freeEnd{shape: copyOf[from], begin: fromCell == vsd.FromCellBegin}
			if fe.shape != nil && !seen[fe] {
				seen[fe] = true
				frees = append(frees, fe)
			}
		}
	}
	return inner, frees, outside, nil
}

// insertConnectCopies appends a copy of each Connect row of rows to
// its own Connects element (the end of its Connect slot, each after
// the previous copy), with FromSheet and ToSheet renumbered by ids.
func (w *Workspace) insertConnectCopies(part string, rows []*tree.Node, ids map[uint32]uint32) error {
	var prev *tree.Node
	for _, r := range rows {
		connects := r.Parent()
		cp, err := w.core.Copy(r)
		if err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
		from, _ := connectID(r, "FromSheet")
		to, _ := connectID(r, "ToSheet")
		set := []core.NodeAttr{
			{Node: cp, Name: "FromSheet", Value: strconv.FormatUint(uint64(ids[from]), 10)},
			{Node: cp, Name: "ToSheet", Value: strconv.FormatUint(uint64(ids[to]), 10)},
		}
		var pos core.Position
		if prev != nil && prev.Parent() == connects {
			pos = core.After(prev, nil)
		} else {
			pos, err = w.core.SlotEnd(connects, "v:Connects", vsdxNS.Name(vsd.ElemConnect), true, nil, nil)
			if err != nil {
				return fmt.Errorf("vsdx edit: %w", err)
			}
		}
		if err := w.core.Insert(part, pos, cp, set); err != nil {
			return err
		}
		prev = cp
	}
	return nil
}
