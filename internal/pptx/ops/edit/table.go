package edit

import (
	"errors"
	"fmt"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// Errors of Workspace.TableCell.
var (
	// ErrTableUnreadable: the table's grid is inconsistent
	// (derive.ErrTableGrid), so which cell an address names is not known.
	ErrTableUnreadable = errors.New("edit: the table cannot be read")
	// ErrMergedCell: the cell is covered by another cell's span.
	ErrMergedCell = errors.New("edit: the cell is merged into another")
	// ErrNoCellBody: the cell has no a:txBody.
	ErrNoCellBody = errors.New("edit: the cell has no text body")
)

// cellBodyType is the complex type of a table cell's a:txBody.
const cellBodyType = "a:CT_TextBody"

// isCellBody reports whether e is a table cell's a:txBody.
func isCellBody(e *tree.Node) bool {
	return derive.Is(e, derive.DML, "txBody") && derive.Is(e.Parent(), derive.DML, "tc")
}

// TableCell resolves the cell at row and col (1-based; a row holds one
// cell per grid column, so col is the grid column) of the table frame at
// ref and returns a Handle on its text body in every branch. It declares
// the frame, in every branch, as a target of the plan, so the cell's
// content may change; the Handle's elements are the cells' a:txBody,
// which TextBody returns and ReplaceParagraphs writes. It fails with
// ErrNoObject for an object that is not a table or a cell outside the
// grid, ErrTableUnreadable for a table whose grid is inconsistent,
// ErrMergedCell for a cell another cell's span covers and ErrNoCellBody
// for a cell without a text body; every branch must have the cell.
func (w *Workspace) TableCell(ref Ref, row, col int) (*Handle, error) {
	e, err := w.find(ref.part, ref.id, ref.ord)
	if err != nil {
		return nil, err
	}
	br, err := counterparts(e)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", ref, err)
	}
	label := ref.String() + "/row:" + strconv.Itoa(row) + "/cell:" + strconv.Itoa(col)
	bodies := make([]*tree.Node, 0, len(br))
	for i, b := range br {
		if !derive.Is(b, derive.PML, "graphicFrame") {
			return nil, fmt.Errorf("%w: %s is not a table, so it has no cells", ErrNoObject, ref.Short())
		}
		tbl, isTable := derive.TableElem(b)
		switch {
		case !isTable:
			return nil, fmt.Errorf("%w: %s is not a table, so it has no cells", ErrNoObject, ref.Short())
		case tbl == nil:
			return nil, fmt.Errorf("%w: %s: the frame has no a:tbl", ErrTableUnreadable, ref.Short())
		}
		g := derive.ReadTable(tbl)
		if g.CellsErr != nil {
			return nil, fmt.Errorf("%w: %s: %w", ErrTableUnreadable, ref.Short(), g.CellsErr)
		}
		if row < 1 || row > len(g.Cells) || col < 1 || col > len(g.Cells[row-1]) {
			return nil, fmt.Errorf("%w: %s has %d rows of %d cells; there is no row %d cell %d", ErrNoObject, ref.Short(), len(g.Cells), cols(g), row, col)
		}
		c := g.Cells[row-1][col-1]
		switch {
		case c.Merged():
			return nil, fmt.Errorf("%w: %s row %d cell %d is covered by another cell's span (merged); write the cell that spans it", ErrMergedCell, ref.Short(), row, col)
		case c.Body == nil:
			return nil, fmt.Errorf("%w: %s row %d cell %d (branch %d)", ErrNoCellBody, ref.Short(), row, col, i)
		}
		bodies = append(bodies, c.Body)
	}
	w.core.Target(ref.part, ref.String(), br)
	return &Handle{Handle: w.core.Peek(ref.part, label, bodies), w: w, ref: ref, cell: true}, nil
}

// cols returns the number of cells in a table's rows, 0 for none.
func cols(g derive.Table) int {
	if len(g.Cells) == 0 {
		return 0
	}
	return len(g.Cells[0])
}
