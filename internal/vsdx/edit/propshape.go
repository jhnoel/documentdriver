package edit

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// propShape returns the resolver shape of shapeNode as read resolves
// it: its own sheet and MasterShape, and the Master of the nearest
// shape at or above it that stores one, so a sub-shape of a group
// master instance (MasterShape, no Master of its own) inherits from
// its master shape as read shows it (hunt finding 6).
func propShape(shapeNode *tree.Node) *inherit.Shape {
	s, _ := sheet.Index(shapeNode)
	is := &inherit.Shape{Sheet: s}
	if mshape, ok := shapeNode.Attr("MasterShape"); ok {
		if id, err := strconv.ParseUint(mshape, 10, 32); err == nil {
			is.MasterShape, is.HasMShape = uint32(id), true
		}
	}
	for n := shapeNode; n != nil; n = n.Parent() {
		if !isElem(n, vsd.ElemShape) {
			continue
		}
		if master, ok := n.Attr("Master"); ok {
			if id, err := strconv.ParseUint(master, 10, 32); err == nil {
				is.Master, is.HasMaster = uint32(id), true
			}
			break
		}
	}
	return is
}
