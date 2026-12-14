package edit

import (
	"errors"
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// HyperlinkRow is one Hyperlink row to write: its row name and the
// stored V of each cell of vsd.HyperlinkCells, in that order (the
// booleans as "0" or "1").
type HyperlinkRow struct {
	Name string
	V    [len(vsd.HyperlinkCells)]string
}

// SetHyperlinks replaces the Hyperlink section of the shape at shape
// with rows: the shape's own section (whatever it holds, a Del
// section included) is replaced by one holding rows in order, each
// row with every cell of vsd.HyperlinkCells, or removed when rows is
// empty; a shape with no section gets one in schema order. It writes
// only the shape's own sheet: the caller refuses a shape whose master
// stores Hyperlink rows. A missing shape is an ErrNotFound error.
func (w *Workspace) SetHyperlinks(shape string, rows []HyperlinkRow) error {
	for _, r := range rows {
		if r.Name == "" {
			return errors.New("vsdx edit: a hyperlink row has no name")
		}
	}
	part, shapeNode, err := w.shapeForProp(shape)
	if err != nil {
		return err
	}
	h := w.core.Target(part, shape, []*tree.Node{shapeNode})
	old := findChild(shapeNode, vsd.ElemSection, vsd.SectionHyperlink)
	if len(rows) == 0 {
		if old == nil {
			return nil
		}
		if err := h.RemoveNode(old); err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
		return nil
	}
	frag := hyperlinkSectionFragment(rows)
	nodes, err := w.core.Parse(shapeNode, frag, nil)
	if err != nil {
		return fmt.Errorf("vsdx edit: Hyperlink section: %w", err)
	}
	if len(nodes) != 1 || nodes[0].Kind() != tree.ElementNode || !isElem(nodes[0], vsd.ElemSection) {
		return errors.New("vsdx edit: Hyperlink fragment is not a single Section element")
	}
	if old != nil {
		if err := h.ReplaceWith(old, nodes[0]); err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
		return nil
	}
	pos, err := w.core.SlotEnd(shapeNode, "v:Shape", vsdxNS.Name(vsd.ElemSection), true, nil, nil)
	if err != nil {
		return fmt.Errorf("vsdx edit: %w", err)
	}
	if err := w.core.Insert(part, pos, nodes[0], nil); err != nil {
		return fmt.Errorf("vsdx edit: %w", err)
	}
	return nil
}

// hyperlinkSectionFragment returns the Hyperlink Section holding rows
// as XML, each Row named by its name with one Cell per entry of
// vsd.HyperlinkCells.
func hyperlinkSectionFragment(rows []HyperlinkRow) []byte {
	var b strings.Builder
	b.WriteString("<Section N='" + vsd.SectionHyperlink + "'>")
	for _, r := range rows {
		b.WriteString("<Row N='" + xmlscan.EscapeAttr(r.Name, '\'') + "'>")
		for i, cell := range vsd.HyperlinkCells {
			b.WriteString(propCellFragment(cell, r.V[i], ""))
		}
		b.WriteString("</Row>")
	}
	b.WriteString("</Section>")
	return []byte(b.String())
}
