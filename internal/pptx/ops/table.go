package ops

import (
	"errors"
	"fmt"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/prop"
)

// CellAt is a table cell's place in its table: Row and Col count from 1,
// and since a row holds one cell per grid column, Col is the grid
// column. The zero CellAt names the object itself.
type CellAt struct{ Row, Col int }

// IsZero reports whether c names no cell.
func (c CellAt) IsZero() bool { return c == CellAt{} }

// cellSuffix splits a cell address, slide3/s17/row:2/cell:1 (or
// $name/row:2/cell:1), into the object's address and the cell. An
// address without /row: is the object's, with the zero CellAt. A
// malformed suffix is an error.
func cellSuffix(at string) (string, CellAt, error) {
	i := strings.Index(at, "/row:")
	if i < 0 {
		return at, CellAt{}, nil
	}
	rest := at[i+1:]
	r, c, ok := strings.Cut(rest, "/")
	if !ok || !strings.HasPrefix(c, "cell:") {
		return "", CellAt{}, fmt.Errorf("%q: a cell is row:R/cell:C after the table, such as %s/row:1/cell:2", at, at[:i])
	}
	row, err1 := positive(strings.TrimPrefix(r, "row:"))
	col, err2 := positive(strings.TrimPrefix(c, "cell:"))
	if err1 != nil || err2 != nil {
		return "", CellAt{}, fmt.Errorf("%q: row and cell count from 1, with no leading zero, such as %s/row:1/cell:2", at, at[:i])
	}
	return at[:i], CellAt{Row: row, Col: col}, nil
}

// positive parses a decimal integer of at least 1, digits only, with no
// leading zero (the form read shows; docx addresses refuse one too).
func positive(s string) (int, error) {
	if s == "" || strings.TrimLeft(s, "0123456789") != "" {
		return 0, errors.New("not a number")
	}
	if s[0] == '0' && len(s) > 1 {
		return 0, errors.New("a leading zero")
	}
	n, err := strconv.Atoi(s)
	if err != nil || n < 1 {
		return 0, errors.New("not positive")
	}
	return n, nil
}

// textTarget resolves the target of a text operation: the object at id
// on slide, or with a cell its table's cell (cellTarget).
func (t *Tx) textTarget(slide, id string, cell CellAt) (*edit.Handle, error) {
	if cell.IsZero() {
		h, err := t.target(slide, id)
		if err != nil {
			return nil, refuseAt("at", "", err)
		}
		return h, refuseAt("at", "", holdsText(h))
	}
	return t.cellTarget(slide, id, cell)
}

// holdsText fails unless the object may hold text: a shape (p:sp) does;
// a connector, picture or group has no text body in the schema.
func holdsText(h *edit.Handle) error {
	if k := h.Kind(); k != "sp" {
		return fmt.Errorf("%s is a %s, which holds no text; only shapes do", h.Ref(), edit.KindName(k))
	}
	return nil
}

// cellTarget resolves the cell of the table frame at id on slide and
// declares the frame as the operation's target (edit.Workspace.TableCell).
// A table frame is otherwise read-only; its cells' text bodies are the
// part a text operation writes. A table whose grid cannot be read is
// refused as unreadable (prop.ErrNotDerived, unreadable_target); a
// merged-away cell or one without a text body is refused.
func (t *Tx) cellTarget(slide, id string, cell CellAt) (*edit.Handle, error) {
	ref, err := t.resolve(slide, id)
	if err != nil {
		return nil, err
	}
	h, err := t.ws.TableCell(ref, cell.Row, cell.Col)
	if errors.Is(err, edit.ErrTableUnreadable) {
		return nil, fmt.Errorf("%w: %w", prop.ErrNotDerived, err)
	}
	if err != nil {
		addr := fmt.Sprintf("%s/row:%d/cell:%d", written(slide, id), cell.Row, cell.Col)
		if errors.Is(err, edit.ErrNoObject) || errors.Is(err, edit.ErrBadAddress) {
			return nil, addrNotFound("at", addr, err)
		}
		return nil, refuseAt("at", addr, err)
	}
	return h, nil
}
