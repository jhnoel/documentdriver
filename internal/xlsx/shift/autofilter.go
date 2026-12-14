package shift

import (
	"errors"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// The sheet's filter and sort records: a worksheet's <autoFilter>
// (CT_AutoFilter, ECMA-376 Part 1 §18.3.1.2) and a worksheet-level
// <sortState> (CT_SortState, §18.3.1.92). A table part's own autoFilter
// is Table's.

// ShiftAutoFilter rewrites one worksheet <autoFilter> element for e on
// its sheet: its ref (ShiftSqref; a filter a delete removes whole is
// refused, as before), each filterColumn@colId (an offset from the
// ref's first column: on a column edit it follows its column, and a
// filterColumn whose column is deleted goes), and its sortState as
// ShiftSortState does. A filter holding an extension list (x14
// criteria) is refused when a column edit reaches its columns: the
// tool does not read inside it.
//
//nolint:revive // exported: the name says which element it shifts.
func ShiftAutoFilter(src string, e formula.Edit) (string, error) {
	return shiftFilterXML(src, "autoFilter", e)
}

// ShiftSortState rewrites one <sortState> element for e on its sheet:
// sortState@ref and each sortCondition@ref shift as ShiftSqref shifts
// them; a sortCondition a delete removes whole goes, and so does the
// sortState when its own ref is removed whole ("" then).
//
//nolint:revive // exported: the name says which element it shifts.
func ShiftSortState(src string, e formula.Edit) (string, error) {
	return shiftFilterXML(src, "sortState", e)
}

// filterFrame is one open element of shiftFilterXML: its tag, and
// whether it goes (its whole span is removed at its end tag).
type filterFrame struct {
	tag    xmlscan.Token
	remove bool
}

// shiftFilterXML rewrites src, one autoFilter or sortState element
// (root), for e; see ShiftAutoFilter and ShiftSortState. An element
// inside one that goes is not rewritten.
func shiftFilterXML(src, root string, e formula.Edit) (string, error) {
	cols := e.Kind == formula.InsertCols || e.Kind == formula.DeleteCols
	var patches []xmlscan.Edit
	var stack []filterFrame
	seen, gone := false, false
	oldC0, oldC2, newC0, newC2 := 0, 0, 0, 0
	removing := 0 // open elements at or under one that goes
	for pos := 0; pos < len(src); {
		t, err := xmlscan.Next(src, pos)
		if err != nil {
			return "", err
		}
		pos = t.End
		if t.Kind == xmlscan.EndTag {
			if len(stack) == 0 || stack[len(stack)-1].tag.Name(src) != t.Name(src) {
				return "", errors.New("mismatched element tag")
			}
			f := stack[len(stack)-1]
			stack = stack[:len(stack)-1]
			if removing > 0 {
				removing--
				if f.remove {
					patches = append(patches, xmlscan.Edit{Start: f.tag.Start, End: t.End})
				}
			}
			continue
		}
		if !t.IsElement() {
			continue
		}
		name := t.Local(src)
		if len(stack) == 0 {
			if seen || name != root {
				return "", errors.New("unexpected element root")
			}
			seen = true
		}
		if removing > 0 {
			if t.Kind == xmlscan.StartTag {
				stack = append(stack, filterFrame{tag: t})
				removing++
			}
			continue
		}
		remove := false
		switch {
		case len(stack) == 0 && name == "autoFilter":
			a, ok := xmlscan.FindAttr(src, t, "ref")
			if !ok {
				// A defect the input has (ref is required): nothing
				// to shift, and its columns are kept.
				break
			}
			value := xmlscan.DecodeAttr(a.Raw(src))
			r, bad, ok := formula.ParseRefBody(value)
			if !ok {
				return "", errors.New("invalid autoFilter ref")
			}
			if bad {
				// #REF!: a defect the input has; it names nothing and
				// is kept, with its columns.
				break
			}
			shifted, err := ShiftSqref(value, e)
			if err != nil {
				return "", err
			}
			if shifted == "" {
				return "", &Refused{Construct: "autoFilter reference"}
			}
			_, oldC0, _, oldC2 = r.Bounds()
			n, _, ok := formula.ParseRefBody(shifted)
			if !ok {
				return "", errors.New("invalid shifted autoFilter ref")
			}
			_, newC0, _, newC2 = n.Bounds()
			if shifted != value {
				patches = append(patches, xmlscan.Edit{Start: a.ValueStart, End: a.ValueEnd, Text: xmlscan.EscapeAttr(shifted, a.Quote(src))})
			}
		case len(stack) == 1 && root == "autoFilter" && name == "filterColumn" && cols && oldC0 > 0:
			a, ok := xmlscan.FindAttr(src, t, "colId")
			if !ok {
				return "", errors.New("filterColumn without colId")
			}
			id, err := strconv.Atoi(a.Raw(src))
			if err != nil || id < 0 || id >= formula.MaxCols {
				return "", errors.New("invalid filterColumn colId")
			}
			col := oldC0 + id
			switch {
			case e.Kind == formula.DeleteCols && col >= e.At && col < e.At+e.Count:
				remove = true
			case e.Kind == formula.DeleteCols && col >= e.At+e.Count:
				col -= e.Count
			case e.Kind == formula.InsertCols && col >= e.At:
				col += e.Count
			}
			if !remove && col-newC0 != id {
				if col < newC0 || col > newC2 {
					return "", &Refused{Construct: "autoFilter column"}
				}
				patches = append(patches, xmlscan.Edit{Start: a.ValueStart, End: a.ValueEnd, Text: strconv.Itoa(col - newC0)})
			}
		case len(stack) == 1 && root == "autoFilter" && name == "extLst" && cols && oldC0 > 0 && e.At <= oldC2:
			return "", &Refused{Construct: "autoFilter extension list"}
		case name == "sortState" || name == "sortCondition":
			a, ok := xmlscan.FindAttr(src, t, "ref")
			if !ok {
				break // a defect the input has, kept as it is
			}
			value := xmlscan.DecodeAttr(a.Raw(src))
			shifted, err := ShiftSqref(value, e)
			if err != nil {
				return "", err
			}
			switch {
			case shifted == "" && len(stack) == 0:
				gone = true
			case shifted == "":
				remove = true
			case shifted != value:
				patches = append(patches, xmlscan.Edit{Start: a.ValueStart, End: a.ValueEnd, Text: xmlscan.EscapeAttr(shifted, a.Quote(src))})
			}
		}
		if remove {
			if t.Kind == xmlscan.EmptyTag {
				patches = append(patches, xmlscan.Edit{Start: t.Start, End: t.End})
				continue
			}
			removing = 1
		}
		if t.Kind == xmlscan.StartTag {
			stack = append(stack, filterFrame{tag: t, remove: remove})
		}
	}
	if !seen || len(stack) != 0 {
		return "", errors.New("incomplete element XML")
	}
	if gone {
		return "", nil
	}
	return xmlscan.Apply(src, patches)
}
