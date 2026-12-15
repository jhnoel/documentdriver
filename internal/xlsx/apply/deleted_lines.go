package apply

import (
	"fmt"

	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// shownLines returns deleted with each row and column address (in the
// input's numbering, as origins lists them) cut to the lines the input
// held something in (R1: deleted lists only what read showed in the
// input; an empty row is not a unit that went away). A line holds
// something when the input stores in it a cell with a value, a formula
// or a style other than the default, a row element with attributes
// other than r and spans, or a cols run with attributes other than min
// and max (what the edge rule C7 counts, edgeLines). An address whose
// lines held nothing is left out; one whose held lines are not
// consecutive is listed as their runs, in order. Other addresses are
// kept as they are, and so is a line address on a sheet the input
// cannot read (what it held cannot be derived).
//
// Cost: nothing when deleted holds no row or column address; otherwise
// the input opened once (its workbook) and, per address, its sheet's
// index (rows) or cols and one scan of its band.
func shownLines(input []byte, deleted []string) (_ []string, err error) {
	var ws *edit.Workspace
	var pkg *opc.Package
	defer func() {
		if pkg == nil {
			return
		}
		if cerr := pkg.Close(); cerr != nil && err == nil {
			err = fmt.Errorf("apply: close the reopened input: %w", cerr)
		}
	}()
	out := make([]string, 0, len(deleted))
	for _, d := range deleted {
		ref, perr := model.ParseRef(d)
		if perr != nil || ref.Kind != model.RefRange || ref.Range.Kind == formula.Cells {
			out = append(out, d)
			continue
		}
		if ws == nil {
			if pkg, err = opc.OpenBytes(input, opc.DefaultLimits()); err != nil {
				return nil, fmt.Errorf("apply: reopen the input: %w", err)
			}
			if ws, err = edit.New(pkg); err != nil {
				return nil, fmt.Errorf("apply: reopen the input: %w", err)
			}
		}
		rows := ref.Range.Kind == formula.Rows
		r1, c1, r2, c2 := ref.Range.Normalized().Bounds()
		lo, hi := c1, c2
		if rows {
			lo, hi = r1, r2
		}
		s, serr := ws.Sheet(ref.Sheet)
		if serr != nil {
			out = append(out, d)
			continue
		}
		held, herr := heldLines(s, rows, lo, hi)
		if herr != nil {
			out = append(out, d)
			continue
		}
		for i := 0; i < len(held); {
			if !held[i] {
				i++
				continue
			}
			j := i
			for j+1 < len(held) && held[j+1] {
				j++
			}
			if rows {
				out = append(out, model.Rows(ref.Sheet, lo+i, lo+j))
			} else {
				out = append(out, model.Cols(ref.Sheet, lo+i, lo+j))
			}
			i = j + 1
		}
	}
	return out, nil
}

// heldLines reports, for each line lo..hi of s (rows when rows, else
// columns), whether it holds something as shownLines counts it.
func heldLines(s *edit.Sheet, rows bool, lo, hi int) ([]bool, error) {
	held := make([]bool, hi-lo+1)
	if rows {
		for _, l := range rowsIn(s.Index(), lo, hi) {
			attrs, found, err := s.RowAttrs(l)
			if err != nil {
				return nil, err
			}
			for _, a := range attrs {
				if found && a.Name != "r" && a.Name != "spans" {
					held[l-lo] = true
				}
			}
		}
	} else {
		runs, err := colRunAttrs(s)
		if err != nil {
			return nil, err
		}
		for _, r := range runs {
			if r.attrs == "" {
				continue
			}
			for c := max(r.min, lo); c <= min(r.max, hi); c++ {
				held[c-lo] = true
			}
		}
	}
	r1, c1, r2, c2 := 1, lo, formula.MaxRows, hi
	if rows {
		r1, c1, r2, c2 = lo, 1, hi, formula.MaxCols
	}
	err := s.Each(r1, c1, r2, c2, func(c edit.Cell) error {
		if !c.Exists {
			return nil
		}
		raw := c.Raw
		if raw.HasV || raw.HasIS || raw.F.Present || !raw.SOK || raw.S != 0 {
			line := c.Col
			if rows {
				line = c.Row
			}
			held[line-lo] = true
		}
		return nil
	})
	return held, err
}
