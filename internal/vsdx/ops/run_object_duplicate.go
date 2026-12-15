package ops

import (
	"errors"
	"fmt"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Run implements object.duplicate: it resolves at through aliases,
// refuses what the op's refusals list (stencils; a container, list,
// callout or member of one, an OLE object or ink, anywhere in the
// copied subtree; a sub-shape a master instance inherits), copies the
// shape with everything nested in it just after the original
// (edit.DuplicateShape: new IDs, references and glue inside the copy
// renumbered, glue to outside shapes dropped from the copy's ends),
// then moves the copy by dx, dy through object.move when either is
// not 0. The alias names the copy; changed lists the copy and then
// every shape copied inside it, in document order. A missing shape is
// not_found at at.
func (s *ObjectDuplicateSpec) Run(ws *edit.Workspace, aliases map[string]string, units string, src ids.Source) (string, []string, []string, string, error) {
	shapeAddr, err := resolveShape(s.At, aliases)
	if err != nil {
		return "", nil, nil, "", err
	}
	if ws.Doc().Kind == doc.Stencil {
		return "", nil, nil, "", cli.Errorf(cli.CodeOperationFailed, "at", "%s is in a stencil: stencils cannot be edited", shapeAddr)
	}
	if err := inheritedSubShapeRefusalFor(ws, shapeAddr, "at", "duplicate"); err != nil {
		return "", nil, nil, "", err
	}
	if err := duplicateSubtreeRefusal(ws, shapeAddr); err != nil {
		return "", nil, nil, "", err
	}
	addrs, err := ws.DuplicateShape(shapeAddr, src.GUID)
	if err != nil {
		return "", nil, nil, "", duplicateEditError(err, shapeAddr)
	}
	stale := ""
	if s.DX != 0 || s.DY != 0 {
		mv := &ObjectMoveSpec{At: addrs[0], DX: s.DX, DY: s.DY}
		_, _, _, st, err := mv.Run(ws, aliases, units, src)
		if err != nil {
			if ce, ok := errors.AsType[*cli.Error](err); ok {
				// The copy's address is new to the agent: say whose copy
				// the move refused.
				moved := *ce
				moved.Message = "moving the copy " + addrs[0] + " of " + shapeAddr + " by dx, dy: " + ce.Message
				return "", nil, nil, "", &moved
			}
			return "", nil, nil, "", err
		}
		stale = st
	}
	return addrs[0], addrs, nil, stale, nil
}

// duplicateSubtreeRefusal reports the refusal of copying the shape at
// addr: a shape nested in it whose ID does not parse
// (unreadable_target: the op cannot number the copy), or the shape or
// any shape nested in it is a container, list or
// callout or a member of one (shapeRefusal with members), or an OLE
// object or ink (a Foreign shape whose ForeignData is not a picture).
// A shape or page that cannot be found gives nil, so the edit layer's
// own error for the target stands.
func duplicateSubtreeRefusal(ws *edit.Workspace, addr string) error {
	d, node, a, ok := targetNode(ws, addr)
	if !ok {
		return nil
	}
	r := inherit.New(d)
	pageAddr := vsd.PageID(a.Container, a.PageDup)
	var refusal error
	node.Walk(func(n *tree.Node) bool {
		if refusal != nil {
			return false
		}
		if n.Kind() != tree.ElementNode || n.Local() != vsd.ElemShape || !vsd.IsMain(n.Space()) {
			return true
		}
		if vsd.Deleted(n) {
			return false
		}
		at := addr
		if n != node {
			raw, _ := n.Attr("ID")
			id, err := strconv.ParseUint(raw, 10, 32)
			if err != nil {
				// The copy needs every copied shape's ID to number it:
				// the target is unreadable for this op (§10), refused
				// here, not as internal or at save.
				refusal = &cli.Error{Code: cli.CodeUnreadableTarget, Path: "at",
					Message: addr + " cannot be duplicated: a shape inside it has no readable ID",
					Detail:  fmt.Sprintf("Shape ID %q is not a shape ID", raw)}
				return false
			}
			at = vsd.ShapeID(pageAddr, uint32(id), 1)
		}
		if err := nodeRefusal(r, n, at, "at", true); err != nil {
			refusal = err
			return false
		}
		if typ, _ := n.Attr("Type"); typ == vsd.ShapeTypeForeign && !isPictureForeign(n) {
			refusal = cli.Errorf(cli.CodeOperationFailed, "at", "%s is an OLE object or ink (a Foreign shape that is not a picture): it is not duplicated in v1", at)
			return false
		}
		return true
	})
	return refusal
}

// isPictureForeign reports whether the Foreign shape node holds a
// picture: a ForeignData of a bitmap or metafile ForeignType with a
// Rel, as read's picture kind is decided.
func isPictureForeign(node *tree.Node) bool {
	for c := range node.ElementsSeq() {
		if c.Local() != vsd.ElemForeignData || !vsd.IsMain(c.Space()) {
			continue
		}
		typ, _ := c.Attr("ForeignType")
		switch typ {
		case "Bitmap", "Metafile", "EnhMetaFile":
			return foreignRelID(c) != ""
		}
		return false
	}
	return false
}

// duplicateEditError maps an edit.DuplicateShape failure: a missing
// shape is not_found at at, an unreadable page stays
// unreadable_target, a page with no free shape ID stays as it is (apply
// refuses it at the op), the copy's refusals (a shared ID, a formula
// naming a shape by name, glue the copy cannot drop) are
// operation_failed at at, anything else internal.
func duplicateEditError(err error, addr string) error {
	switch {
	case errors.Is(err, edit.ErrNotFound):
		return cli.Errorf(cli.CodeNotFound, "at", "%s", err)
	case errors.Is(err, edit.ErrIDSpace):
		a, perr := vsd.Parse(addr)
		if perr != nil {
			return cli.Errorf(cli.CodeInternal, "", "object.duplicate: %v", err)
		}
		return idSpaceError(err, vsd.PageID(a.Container, a.PageDup))
	case errors.Is(err, edit.ErrSharedID):
		return cli.Errorf(cli.CodeOperationFailed, "at", "%s cannot be duplicated: %v (references to it would be ambiguous)", addr, err)
	case errors.Is(err, edit.ErrForeignRef):
		return cli.Errorf(cli.CodeOperationFailed, "at", "%s cannot be duplicated: %v; the copy's reference could not follow it", addr, err)
	case errors.Is(err, edit.ErrOutsideGlue):
		return cli.Errorf(cli.CodeOperationFailed, "at", "%s cannot be duplicated: %v", addr, err)
	}
	if _, ok := errors.AsType[*edit.Unreadable](err); ok {
		return err
	}
	if _, ok := errors.AsType[*edit.ShapeIDsExhausted](err); ok {
		return err
	}
	return cli.Errorf(cli.CodeInternal, "", "object.duplicate: %v", err)
}
