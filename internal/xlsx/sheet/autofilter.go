package sheet

import (
	"errors"
	"fmt"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The sheet's filter: the worksheet's <autoFilter> element (main
// namespace, CT_AutoFilter, ECMA-376 Part 1 §18.3.1.2) read on xmlscan.
// A table part's own autoFilter is not read here.

// FilterOperatorEnum is the schema type of customFilter@operator.
const FilterOperatorEnum = "x:ST_FilterOperator"

// FilterKind is what a filterColumn's criteria element is.
type FilterKind uint8

// The criteria kinds. FilterNone is a filterColumn with no criteria
// (button settings only); FilterOther any criteria element the tool
// does not model (dynamicFilter, top10, colorFilter, iconFilter, an
// extension list, or more than one criteria element).
const (
	FilterNone FilterKind = iota
	FilterValues
	FilterCustom
	FilterOther
)

// CustomFilter is one customFilter: Operator as stored ("" is the
// schema default, equal) and Val, its value as decoded.
type CustomFilter struct {
	Operator, Val string
}

// FilterColumn is one filterColumn of an autoFilter.
type FilterColumn struct {
	// ColID is filterColumn@colId, the offset of the column from the
	// filter's first column.
	ColID int
	// HiddenButton and NoButton are hiddenButton="1" and
	// showButton="0" (the button settings; neither hides rows).
	HiddenButton, NoButton bool
	// Kind is what the criteria are.
	Kind FilterKind
	// Values and Blank are a FilterValues column's filter@val texts, in
	// order, and filters@blank. Opaque is set when the filters element
	// holds anything else (a dateGroupItem, a calendarType): criteria
	// read cannot show faithfully.
	Values []string
	Blank  bool
	// Custom and And are a FilterCustom column's customFilter elements
	// (one or two) and customFilters@and.
	Custom []CustomFilter
	And    bool
	// What names the criteria element of a FilterOther column, or what
	// makes a values or custom column Opaque.
	What   string
	Opaque bool
}

// AutoFilter is a worksheet <autoFilter> read by ReadAutoFilter.
type AutoFilter struct {
	// Root is the element's start tag.
	Root xmlscan.Token
	// Ref is autoFilter@ref as decoded; Box is it parsed, RefOK whether
	// it parsed as one area of cells.
	Ref   string
	Box   Box
	RefOK bool
	// Columns are its filterColumn children in order.
	Columns []FilterColumn
	// Sort is set when it holds a sortState, Ext when an extension list,
	// Other when another child or text.
	Sort, Ext, Other bool
}

// Criteria reports whether any column of f has criteria (they hide
// rows), or f holds an extension list (Excel 2010 criteria).
func (f AutoFilter) Criteria() bool {
	if f.Ext {
		return true
	}
	for _, c := range f.Columns {
		if c.Kind != FilterNone {
			return true
		}
	}
	return false
}

// AutoFilterSpans returns the byte spans of the top-level autoFilter
// elements (main namespace) the scan met, in order. A sheet has at most
// one; a scan of a file with two returns both.
func (ix *Index) AutoFilterSpans() [][2]int { return ix.autoFilters }

// ReadAutoFilter reads xml, one <autoFilter> element (any prefix) as
// edit.Sheet.Element gives it. Errors: xml that is not one element
// xmlscan can lex, a root other than autoFilter, a missing ref, a
// filterColumn without a valid colId (0 to the grid's columns) or the
// same colId twice. A ref that does not parse is not an error (RefOK).
func ReadAutoFilter(xml string) (AutoFilter, error) {
	var f AutoFilter
	root, err := xmlscan.Next(xml, 0)
	if err != nil {
		return f, err
	}
	if !root.IsElement() || root.Local(xml) != "autoFilter" {
		return f, errors.New("sheet: not an autoFilter element")
	}
	f.Root = root
	ref, ok := xmlscan.FindAttr(xml, root, "ref")
	if !ok {
		return f, errors.New("sheet: autoFilter without ref")
	}
	f.Ref = ref.Value(xml)
	if r, bad, ok := formula.ParseRefBody(f.Ref); ok && !bad && r.Kind == formula.Cells && !strings.Contains(f.Ref, "$") {
		r1, c1, r2, c2 := r.Bounds()
		f.Box, f.RefOK = Box{r1, c1, r2, c2}, true
	}
	end := root.End
	if root.Kind == xmlscan.StartTag {
		if _, end, err = xmlscan.ElementEnd(xml, root); err != nil {
			return AutoFilter{}, err
		}
	}
	if end != len(xml) {
		return AutoFilter{}, errors.New("sheet: trailing content after autoFilter")
	}
	ids := map[int]bool{}
	for i := root.End; root.Kind == xmlscan.StartTag && i < end; {
		c, err := xmlscan.Next(xml, i)
		if err != nil {
			return AutoFilter{}, err
		}
		i = c.End
		switch c.Kind {
		case xmlscan.Text:
			if strings.TrimSpace(xml[c.Start:c.End]) != "" {
				f.Other = true
			}
			continue
		case xmlscan.StartTag, xmlscan.EmptyTag:
		default:
			continue // a comment, a PI, the root's end tag
		}
		cend := c.End
		if c.Kind == xmlscan.StartTag {
			if _, cend, err = xmlscan.ElementEnd(xml, c); err != nil {
				return AutoFilter{}, err
			}
		}
		i = cend
		switch c.Local(xml) {
		case "filterColumn":
			col, err := filterColumnOf(xml, c, cend)
			if err != nil {
				return AutoFilter{}, err
			}
			if ids[col.ColID] {
				return AutoFilter{}, fmt.Errorf("sheet: filterColumn colId %d twice", col.ColID)
			}
			ids[col.ColID] = true
			f.Columns = append(f.Columns, col)
		case "sortState":
			f.Sort = true
		case "extLst":
			f.Ext = true
		default:
			f.Other = true
		}
	}
	return f, nil
}

// filterColumnOf reads the filterColumn element whose start tag is t
// and which ends at end. It is part of ReadAutoFilter.
func filterColumnOf(xml string, t xmlscan.Token, end int) (FilterColumn, error) {
	var col FilterColumn
	id, ok := xmlscan.FindAttr(xml, t, "colId")
	if !ok {
		return col, errors.New("sheet: filterColumn without colId")
	}
	n, err := strconv.Atoi(id.Value(xml))
	if err != nil || n < 0 || n >= formula.MaxCols {
		return col, errors.New("sheet: filterColumn with an invalid colId")
	}
	col.ColID = n
	if a, ok := xmlscan.FindAttr(xml, t, "hiddenButton"); ok {
		col.HiddenButton = sml.IsTrue(a.Value(xml))
	}
	if a, ok := xmlscan.FindAttr(xml, t, "showButton"); ok {
		col.NoButton = !sml.IsTrue(a.Value(xml))
	}
	if t.Kind == xmlscan.EmptyTag {
		return col, nil
	}
	for i := t.End; i < end; {
		c, err := xmlscan.Next(xml, i)
		if err != nil {
			return FilterColumn{}, err
		}
		i = c.End
		if !c.IsElement() {
			continue
		}
		cend := c.End
		if c.Kind == xmlscan.StartTag {
			if _, cend, err = xmlscan.ElementEnd(xml, c); err != nil {
				return FilterColumn{}, err
			}
		}
		i = cend
		local := c.Local(xml)
		if col.Kind != FilterNone {
			col.Kind, col.What = FilterOther, "more than one criteria element"
			continue
		}
		switch local {
		case "filters":
			col.Kind = FilterValues
			filtersOf(xml, c, cend, &col)
		case "customFilters":
			col.Kind = FilterCustom
			customOf(xml, c, cend, &col)
		default:
			col.Kind, col.What = FilterOther, local
		}
	}
	return col, nil
}

// filtersOf reads a <filters> element (start tag t, ending at end) into
// col: its filter values and blank flag; anything else (a
// dateGroupItem, a calendarType) makes col Opaque.
func filtersOf(xml string, t xmlscan.Token, end int, col *FilterColumn) {
	for a := range xmlscan.Attrs(xml, t) {
		switch a.Name(xml) {
		case "blank":
			col.Blank = sml.IsTrue(a.Value(xml))
		default:
			col.Opaque, col.What = true, "a filters "+a.Name(xml)+" attribute"
		}
	}
	if t.Kind == xmlscan.EmptyTag {
		return
	}
	for i := t.End; i < end; {
		c, err := xmlscan.Next(xml, i)
		if err != nil {
			col.Opaque, col.What = true, "markup that does not lex"
			return
		}
		i = c.End
		if !c.IsElement() {
			continue
		}
		if c.Kind == xmlscan.StartTag {
			if _, i, err = xmlscan.ElementEnd(xml, c); err != nil {
				col.Opaque, col.What = true, "markup that does not lex"
				return
			}
		}
		v, ok := xmlscan.FindAttr(xml, c, "val")
		if c.Local(xml) != "filter" || !ok || c.Kind == xmlscan.StartTag {
			col.Opaque, col.What = true, c.Local(xml)
			continue
		}
		col.Values = append(col.Values, v.Value(xml))
	}
}

// customOf reads a <customFilters> element (start tag t, ending at end)
// into col: its and flag and customFilter children; anything else, or
// none or more than two (the schema's bounds), makes col Opaque.
func customOf(xml string, t xmlscan.Token, end int, col *FilterColumn) {
	if a, ok := xmlscan.FindAttr(xml, t, "and"); ok {
		col.And = sml.IsTrue(a.Value(xml))
	}
	if t.Kind == xmlscan.StartTag {
		for i := t.End; i < end; {
			c, err := xmlscan.Next(xml, i)
			if err != nil {
				col.Opaque, col.What = true, "markup that does not lex"
				return
			}
			i = c.End
			if !c.IsElement() {
				continue
			}
			if c.Kind == xmlscan.StartTag {
				if _, i, err = xmlscan.ElementEnd(xml, c); err != nil {
					col.Opaque, col.What = true, "markup that does not lex"
					return
				}
			}
			if c.Local(xml) != "customFilter" || c.Kind == xmlscan.StartTag {
				col.Opaque, col.What = true, c.Local(xml)
				continue
			}
			var cf CustomFilter
			if a, ok := xmlscan.FindAttr(xml, c, "operator"); ok {
				cf.Operator = a.Value(xml)
			}
			if a, ok := xmlscan.FindAttr(xml, c, "val"); ok {
				cf.Val = a.Value(xml)
			}
			col.Custom = append(col.Custom, cf)
		}
	}
	if len(col.Custom) == 0 || len(col.Custom) > 2 {
		col.Opaque, col.What = true, "a customFilters element with "+strconv.Itoa(len(col.Custom))+" filters"
	}
}

// ShownColumn is one filterColumn as read shows it and
// range.set_auto_filter takes it back: Col, the sheet column (1-based);
// Values and Blank, or Custom and And, as FilterColumn holds them, the
// operators in snake_case (ShownEnum).
type ShownColumn struct {
	Col    int
	Values []string
	Blank  bool
	Custom []ShownCustom
	And    bool
}

// ShownCustom is one custom condition as read shows it.
type ShownCustom struct{ Operator, Value string }

// ShowAutoFilter returns the columns of f that read shows faithfully (a
// list of values, or one or two custom conditions whose operators are
// schema values), in stored order, and one reason for each thing it
// leaves out: other criteria, button settings, a column outside the
// filter's range, a sort state, an extension list, other markup. f's
// ref must parse (RefOK); otherwise nothing is shown.
func ShowAutoFilter(f AutoFilter) ([]ShownColumn, []string) {
	var out []ShownColumn
	var left []string
	if !f.RefOK {
		return nil, []string{"the filter's range does not parse; its criteria are not shown"}
	}
	for _, c := range f.Columns {
		col := f.Box.C1 + c.ColID
		name := "column " + strconv.Itoa(c.ColID+1) + " of the filter"
		if col <= f.Box.C2 {
			name = "column " + formula.ColumnName(col)
		}
		switch {
		case col > f.Box.C2:
			left = append(left, "the filter has criteria or settings for a "+name+" outside its range; they are not shown")
			continue
		case c.Kind == FilterOther:
			left = append(left, "the filter's criteria on "+name+" ("+c.What+") are read-only and not shown")
			continue
		case c.Opaque:
			left = append(left, "the filter's criteria on "+name+" hold "+c.What+", which auto_filter cannot show; they are read-only and not shown")
			continue
		}
		if c.HiddenButton || c.NoButton {
			left = append(left, "the filter's button setting on "+name+" is not shown")
		}
		s := ShownColumn{Col: col, Values: c.Values, Blank: c.Blank, And: c.And}
		ok := true
		for _, cf := range c.Custom {
			op := cf.Operator
			if op == "" {
				op = "equal"
			}
			shown, valid := ShownEnum(FilterOperatorEnum, op)
			if !valid {
				ok = false
				break
			}
			s.Custom = append(s.Custom, ShownCustom{Operator: shown, Value: cf.Val})
		}
		switch {
		case !ok:
			left = append(left, "the filter's criteria on "+name+" have an operator that is not a schema value; they are read-only and not shown")
		case c.Kind != FilterNone:
			out = append(out, s)
		}
	}
	if f.Sort {
		left = append(left, "the filter's sort state is not shown")
	}
	if f.Ext {
		left = append(left, "the filter holds an extension list (Excel 2010 criteria), which is read-only and not shown")
	}
	if f.Other {
		left = append(left, "the filter holds markup the tool does not model; it is not shown")
	}
	return out, left
}
