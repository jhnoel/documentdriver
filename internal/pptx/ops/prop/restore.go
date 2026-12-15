package prop

import (
	"bytes"
	"errors"
	"slices"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
)

// Restoring the input's bytes (R2(b)): within one plan, a property set
// to a new value and then back to the value the input held must write
// nothing, so the second write puts back the input's own bytes for the
// property, not the codec's form of the value (rot="0" where the input
// had no rot, a line width kept on an invisible line, an alternative
// text re-escaped, an a:noFill without its space).
//
// One mechanism serves every codec: after Set has written want, each
// region of the object that the codec alone writes and reads is put
// back to its input form (core Handle.OriginalBranch) when it differs, and
// kept so only if every branch still shows want; else it is taken back.
// Reading decides, in the object's real context (inheritance, groups),
// so a restore never changes what read shows. A region is the codec's
// alone: no other operation writes in it, except where the region names
// the attributes and children it owns, and then the rest of the element
// must already be as the input stored it, or the region is left as
// written (a move made in the same plan keeps its transform as written).

// region is one part of an object that one codec writes: an element
// found from the object's element, the same way in the live tree and in
// the object's input form.
type region struct {
	// find returns the region's element under object element e, nil when
	// there is none.
	find func(e *tree.Node) *tree.Node
	// part is set when the codec owns only some of the element: the
	// attributes attrs and the children named in kids (by local name).
	// The element's other attributes and children must match the input
	// for the region to be restored.
	part        bool
	attrs, kids []string
}

// owns reports whether node c, a child of the region's element, is the
// codec's.
func (r region) owns(c *tree.Node) bool {
	return c.Kind() == tree.ElementNode && slices.Contains(r.kids, c.Local())
}

// restorable reports whether element cur may be replaced by orig, its
// input form: the whole element is the codec's, or what the codec does
// not own (attributes outside attrs, children outside kids, the
// whitespace between children) is the same in both.
func (r region) restorable(cur, orig *tree.Node) bool {
	if !r.part {
		return true
	}
	skip := func(q string) bool { return slices.Contains(r.attrs, q) }
	if !bytes.Equal(cur.StartTagWithout(skip), orig.StartTagWithout(skip)) {
		return false
	}
	a, b := cur.FirstChild(), orig.FirstChild()
	for {
		for a != nil && r.owns(a) {
			a = a.NextSibling()
		}
		for b != nil && r.owns(b) {
			b = b.NextSibling()
		}
		if a == nil || b == nil {
			return a == b
		}
		if !bytes.Equal(a.Raw(), b.Raw()) {
			return false
		}
		a, b = a.NextSibling(), b.NextSibling()
	}
}

// follow returns the element at path under e, nil when there is none.
func follow(e *tree.Node, path edit.Path) *tree.Node {
	for _, n := range path {
		var next *tree.Node
		for c := range e.ElementsSeq() {
			if n.Matches(c) {
				next = c
				break
			}
		}
		if next == nil {
			return nil
		}
		e = next
	}
	return e
}

// at returns a region finder for the element at path under the object.
func at(path edit.Path) func(*tree.Node) *tree.Node {
	return func(e *tree.Node) *tree.Node { return follow(e, path) }
}

// fillElems are the members of the shape properties' fill choice.
var fillElems = []string{"noFill", "solidFill", "gradFill", "blipFill", "pattFill", "grpFill"}

// fillMember returns the fill choice member of object e's shape
// properties (p:spPr, or p:grpSpPr of a group), nil when it has none.
func fillMember(e *tree.Node) *tree.Node {
	pp := edit.Path{edit.P("spPr")}
	if e.Local() == "grpSp" {
		pp = edit.Path{edit.P("grpSpPr")}
	}
	props := follow(e, pp)
	if props == nil {
		return nil
	}
	for c := range props.ElementsSeq() {
		if derive.Is(c, derive.DML, c.Local()) && slices.Contains(fillElems, c.Local()) {
			return c
		}
	}
	return nil
}

// xfrmOf returns object e's own transform element, nil when it has none.
func xfrmOf(e *tree.Node) *tree.Node {
	path, err := xfrmPath(e)
	if err != nil {
		return nil
	}
	return follow(e, path)
}

// cNvPrAttr is the region of one cNvPr attribute.
func cNvPrAttr(name string) []region {
	return []region{{find: edit.CNvPrOf, part: true, attrs: []string{name}}}
}

// regions are the parts of an object each codec alone writes, by codec
// name. A codec not listed restores nothing: its writes stay as written.
var regions = map[string][]region{
	// The transform's attributes and its offset and extent; a group's
	// child space (a:chOff, a:chExt) is not the codec's, so a group
	// whose child space the plan changed keeps its transform as written.
	"transform": {{find: xfrmOf, part: true, attrs: []string{"rot", "flipH", "flipV"}, kids: []string{"off", "ext"}}},
	"line":      {{find: at(pathLn)}},
	"fill":      {{find: fillMember}},
	"descr":     cNvPrAttr("descr"),
	"title":     cNvPrAttr("title"),
	"name":      cNvPrAttr("name"),
	"hidden":    cNvPrAttr("hidden"),
	"tx_box":    {{find: at(pathCNvSpPr), part: true, attrs: []string{"txBox"}}},
	"text": {{find: at(pathBodyPr), part: true, attrs: derive.BodyAttrs,
		kids: []string{"noAutofit", "normAutofit", "spAutoFit"}}},
}

// restore puts back, region by region, the input's form of each part of
// the object the codec named owns, where it differs from what Set wrote,
// keeping it only while shows reports that every branch still shows the
// value written. It changes nothing in an object the plan made or has
// not changed. A region that cannot be put back is left as written: the
// value is right either way, only its bytes differ.
func restore(h *edit.Handle, codec string, shows func() bool) error {
	rs := regions[codec]
	if len(rs) == 0 {
		return nil
	}
	origs := make([]*tree.Node, h.Branches())
	found := false
	for i := range origs {
		if !h.Elem(i).Modified() {
			continue
		}
		o, ok, err := h.OriginalBranch(i)
		if err != nil {
			return err
		}
		if ok {
			origs[i], found = o, true
		}
	}
	if !found {
		return nil
	}
	for _, r := range rs {
		// What was written, to put back when the restore shows otherwise.
		type swap struct {
			put     *tree.Node
			written []byte
		}
		var done []swap
		undo := func() error {
			for _, s := range slices.Backward(done) {
				if _, err := replaceBy(h, s.put, s.written); err != nil {
					return err
				}
			}
			return nil
		}
		for i, o := range origs {
			if o == nil {
				continue
			}
			cur, was := r.find(h.Elem(i)), r.find(o)
			if cur == nil || was == nil || bytes.Equal(cur.Raw(), was.Raw()) || !r.restorable(cur, was) {
				continue
			}
			written := cur.Raw()
			put, err := replaceBy(h, cur, was.Raw())
			if err != nil {
				continue // left as written
			}
			done = append(done, swap{put, written})
		}
		if len(done) > 0 && !shows() {
			if err := undo(); err != nil {
				return err
			}
		}
	}
	return nil
}

// replaceBy replaces element cur of the handle's object with the element
// parsed from raw, with the namespace bindings in scope at cur, and
// returns it. It changes nothing when raw is not one element the schema
// allows there.
func replaceBy(h *edit.Handle, cur *tree.Node, raw []byte) (*tree.Node, error) {
	nodes, err := h.Workspace().Parse(cur, raw, nil)
	if err != nil {
		return nil, err
	}
	if len(nodes) != 1 {
		return nil, errors.New("not one element")
	}
	if err := h.ReplaceWith(cur, nodes[0]); err != nil {
		return nil, err
	}
	return nodes[0], nil
}
