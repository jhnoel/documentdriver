package vsd

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

// AttrDel is the attribute that marks a ShapeSheet element (a shape,
// a section, a row) deleted locally.
const AttrDel = "Del"

// Deleted reports whether element n is deleted locally: its Del
// attribute holds a true boolean (MS-VSDX Shape_Type and the Visio
// XML reference: "A flag indicating whether the element is deleted
// locally."). Visio writes a deleted Shape inside a master instance
// for a master sub-shape the instance deleted, with MasterShape naming
// the master's shape and the ID 4294967295 (corpus 60973.vsdx). Such a
// shape, and anything under it, is not an object: it is never read,
// found, drawn, addressed or written, and its ID is not one the page
// allocates from.
func Deleted(n *tree.Node) bool {
	v, ok := n.Attr(AttrDel)
	if !ok {
		return false
	}
	b, ok := Bool(v)
	return ok && b
}
