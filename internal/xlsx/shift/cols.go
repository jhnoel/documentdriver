package shift

import (
	"fmt"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// ShiftCols rewrites a <cols> element for e (chunk K8b): a column insert
// moves runs at or after the point and widens a run that spans it (the
// new columns take the run's attributes, as Excel does) and clips a
// run at column XFD, dropping a run it pushes wholly past it (Excel
// drops the formatting of columns pushed off the sheet; a run to 16384
// keeps its end there); a delete shortens or removes the runs it
// covers; a row edit returns xml as it is. Runs stay sorted and
// disjoint; "" when every run goes.
//
//nolint:revive // exported: the frozen API names this operation ShiftCols.
func ShiftCols(xml string, e formula.Edit) (string, error) {
	out, _, err := shiftCols(xml, e, false)
	return out, err
}

// shiftCols is ShiftCols; with hold, the columns an insert pushes past
// XFD are returned in a Held (ruling B52) at their positions after e: a
// run pushed off whole with the text before it, the clipped columns of
// a run that stays as a Tail, and the cols element's own tags when no
// run is left.
func shiftCols(xml string, e formula.Edit, hold bool) (string, *edit.Held, error) {
	if e.Kind == formula.InsertRows || e.Kind == formula.DeleteRows || xml == "" {
		return xml, nil, nil
	}
	if (e.Kind != formula.InsertCols && e.Kind != formula.DeleteCols) || e.At < 1 || e.At > formula.MaxCols || e.Count < 1 || e.Count > formula.MaxCols || (e.Kind == formula.DeleteCols && e.Count > formula.MaxCols-e.At+1) {
		return "", nil, fmt.Errorf("invalid column edit")
	}
	root, runs, err := sheet.ColRuns(xml)
	if err != nil {
		return "", nil, err
	}
	var held *edit.Held
	if hold {
		held = &edit.Held{}
	}
	var edits []xmlscan.Edit
	kept := 0
	prevEnd := root.End
	for _, run := range runs {
		lo, hi := run.Min, run.Max
		lead := prevEnd
		prevEnd = run.End
		if e.Kind == formula.InsertCols {
			if lo >= e.At {
				lo += e.Count
			}
			if hi >= e.At {
				hi += e.Count
			}
			if lo > formula.MaxCols {
				// Every column of the run is pushed past XFD: its
				// formatting goes, as Excel drops it, or is held with
				// the text before it.
				start := run.Start
				if held != nil {
					start = lead
					held.Cols = append(held.Cols, edit.HeldCol{Min: lo, Max: hi, XML: xml[lead:run.End]})
				}
				edits = append(edits, xmlscan.Edit{Start: start, End: run.End, Text: ""})
				continue
			}
			if hi > formula.MaxCols && held != nil {
				held.Cols = append(held.Cols, edit.HeldCol{Min: formula.MaxCols + 1, Max: hi, XML: xml[run.Start:run.End], Tail: true})
			}
			hi = min(hi, formula.MaxCols)
		} else {
			endDelete := e.At + e.Count - 1
			if hi >= e.At {
				if lo > endDelete {
					lo -= e.Count
					hi -= e.Count
				} else if lo >= e.At && hi <= endDelete {
					edits = append(edits, xmlscan.Edit{Start: run.Start, End: run.End, Text: ""})
					continue
				} else {
					if lo >= e.At {
						lo = e.At
					}
					if hi > endDelete {
						hi -= e.Count
					} else {
						hi = e.At - 1
					}
				}
			}
		}
		kept++
		if lo == run.Min && hi == run.Max {
			continue
		}
		edits = append(edits,
			xmlscan.Edit{Start: run.MinAttr.ValueStart, End: run.MinAttr.ValueEnd, Text: strconv.Itoa(lo)},
			xmlscan.Edit{Start: run.MaxAttr.ValueStart, End: run.MaxAttr.ValueEnd, Text: strconv.Itoa(hi)},
		)
	}
	if kept == 0 {
		if held != nil && len(held.Cols) > 0 {
			_, end, err := xmlscan.ElementEnd(xml, root)
			if err != nil {
				return "", nil, err
			}
			held.ColsTags = [2]string{xml[root.Start:root.End], xml[prevEnd:end]}
		}
		return "", held, nil
	}
	out, err := xmlscan.Apply(xml, edits)
	return out, held, err
}
