package ops

import (
	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/place"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// placeVerdict is what placeBack derived for one shape: whether read
// shows the shape, and its text block, where the input placed them.
type placeVerdict struct {
	shape, text bool
}

// placeBack reports whether read shows the shape el of the page
// part part where the input placed it (shape): the box, rot, flip_h
// and flip_v its place cells make now equal, in read's form (two
// decimals of a point, of a degree), those the input's place cells
// make in the same parent frame (rulings A5, D8); and, with that,
// whether its text block's box (place.TextBox of its text cells) is
// the input's too (text). A value a box written back in read's
// rounding recomputes (a LocPin, a TxtPinX of other digits) then goes
// back to the input's bytes with the rest. A 1-D shape is judged by its
// ends, as read shows it (sameEnds), and its text block as a 2-D
// shape's.
// A shape the plan made, and one whose place cannot be derived, are
// inches is whether the plan's units are inches: lengths then compare
// as read shows them in inches (every digit), as shownLength does.
// never back.
func placeBack(ws *edit.Workspace, r *inherit.Resolver, groups groupPlaces, part string, el *tree.Node, inches bool) placeVerdict {
	orig, ok, err := ws.InputSheet(part, el)
	if err != nil || !ok {
		return placeVerdict{}
	}
	height, ok := pageHeightOf(r, part)
	if !ok {
		return placeVerdict{}
	}
	f, m, has, ok := placeFrame(r, groups, el)
	if !ok {
		return placeVerdict{}
	}
	cur, in := addHead(el, m, has), addHead(orig, m, has)
	stCur, stIn := &styleShape{res: r, shape: cur}, &styleShape{res: r, shape: in}
	tCur, ok1 := addTransform(r, cur)
	tIn, ok2 := addTransform(r, in)
	if _, oneD := styleNumberCell(stCur, vsd.CellBeginX); oneD {
		// Read shows a 1-D shape by its ends.
		if !sameEnds(stCur, stIn, f, height, inches) {
			return placeVerdict{}
		}
		if !ok1 || !ok2 {
			return placeVerdict{shape: true}
		}
	} else {
		if !ok1 || !ok2 {
			return placeVerdict{}
		}
		bCur, err1 := place.Box(f, tCur, height)
		bIn, err2 := place.Box(f, tIn, height)
		if err1 != nil || err2 != nil || !sameBox(bCur, bIn, inches) {
			return placeVerdict{}
		}
	}
	txtCur := place.TextBox(currentTextCells(stCur, tCur), tCur, f, height)
	txtIn := place.TextBox(currentTextCells(stIn, tIn), tIn, f, height)
	return placeVerdict{shape: true, text: sameBox(txtCur, txtIn, inches)}
}

// sameEnds reports whether the 1-D shapes cur and in have their begin
// and end points in the same place in read's form (two decimals of a
// point on the page), in frame f of a page height tall, in the
// plan's units (inches: read's full-precision inches).
func sameEnds(cur, in *styleShape, f place.Frame, height float64, inches bool) bool {
	for _, end := range [...][2]string{{vsd.CellBeginX, vsd.CellBeginY}, {vsd.CellEndX, vsd.CellEndY}} {
		var pts [2]geom.Pt
		for i, st := range [...]*styleShape{cur, in} {
			x, okX := styleNumberCell(st, end[0])
			y, okY := styleNumberCell(st, end[1])
			if !okX || !okY {
				return false
			}
			pts[i] = place.Point(f, x, y, height)
		}
		if vsd.ShowPoints(pts[0].X, inches) != vsd.ShowPoints(pts[1].X, inches) || vsd.ShowPoints(pts[0].Y, inches) != vsd.ShowPoints(pts[1].Y, inches) {
			return false
		}
	}
	return true
}

// sameBox reports whether a and b read the same: box, rot and flips in
// read's form (lengths in the plan's units: inches at full
// precision when inches).
func sameBox(a, b geom.Box, inches bool) bool {
	for _, p := range [...][2]float64{{a.X, b.X}, {a.Y, b.Y}, {a.W, b.W}, {a.H, b.H}} {
		if vsd.ShowPoints(p[0], inches) != vsd.ShowPoints(p[1], inches) {
			return false
		}
	}
	if geom.FormatNum(a.Rot) != geom.FormatNum(b.Rot) {
		return false
	}
	return a.FlipH == b.FlipH && a.FlipV == b.FlipV
}

// pageHeightOf returns the height in inches of the page whose contents
// are part, from its PageSheet.
func pageHeightOf(r *inherit.Resolver, part string) (float64, bool) {
	key := opc.PartKey(part)
	for _, e := range r.Doc().Pages {
		if opc.PartKey(e.Part) != key || e.PageSheet == nil {
			continue
		}
		h, err := addPageHeight(r, e.PageSheet)
		return h, err == nil
	}
	return 0, false
}

// groupPlaces holds the place of each group, for the shapes in it: the
// groups of a page can nest deep, and every shape needs all those above
// it. A place is read from the group's own cells, so it holds until those
// change.
type groupPlaces map[*tree.Node]groupPlace

// masterRef is the master a shape inherits, none when has is false.
type masterRef struct {
	id  uint32
	has bool
}

// groupPlace is what a group places its members with.
type groupPlace struct {
	// under is the master the group inherits, which its cells were read
	// with.
	under masterRef
	// t is the group's transform; ok is false when it is not derived.
	t  place.Transform
	ok bool
	// master is the master its members inherit.
	master masterRef
}

// groupPlaceOf returns the place of group g, in a group whose members
// inherit master under.
func groupPlaceOf(r *inherit.Resolver, g *tree.Node, under masterRef) groupPlace {
	h := addHead(g, under.id, under.has)
	p := groupPlace{under: under, master: masterRef{h.Master, h.HasMaster}}
	p.t, p.ok = addTransform(r, h)
	return p
}

// placeFrame returns the frame the shape el is placed in (its groups'
// frames on the page's, as addLocate builds them) and the master its
// sub-shapes resolve against, walking el's group ancestors, at most
// tree.MaxDepth of them. False when a group's transform is not
// derived. places holds the groups read so far.
func placeFrame(r *inherit.Resolver, places groupPlaces, el *tree.Node) (place.Frame, uint32, bool, bool) {
	var groups []*tree.Node
	for p := el.Parent(); p != nil && len(groups) <= tree.MaxDepth; {
		if p.Local() != vsd.ElemShapes {
			break
		}
		g := p.Parent()
		if g == nil || g.Local() != vsd.ElemShape {
			break
		}
		groups = append(groups, g)
		p = g.Parent()
	}
	f, master := place.Page, masterRef{}
	for i := len(groups) - 1; i >= 0; i-- {
		p, read := places[groups[i]]
		if !read || p.under != master {
			p = groupPlaceOf(r, groups[i], master)
			places[groups[i]] = p
		}
		if !p.ok {
			return place.Frame{}, 0, false, false
		}
		f, master = f.Child(p.t), p.master
	}
	return f, master.id, master.has, true
}
