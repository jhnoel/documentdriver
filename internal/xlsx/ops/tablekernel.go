package ops

import (
	"errors"
	"fmt"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The table kernels (table.add and table.delete): strings and values
// in, strings out. The markup is the form Excel writes for a new table
// (corpus: apache-poi WithTable.xlsx and calamine temperature-table.xlsx
// for a table with a header row, apache-poi SingleCellTable.xlsx and
// 56170.xlsx for one without): no xr:uid, totalsRowShown="0", a
// table-wide autoFilter only when the table has a header row (the
// filter's buttons sit in it), and the table style with Excel's default
// stripes.

// TableSpec is a new table as TableXML writes it.
type TableSpec struct {
	// NS is the main namespace of the part (the sheet's).
	NS string
	// ID is table@id, unique among the workbook's tables.
	ID int
	// Name is both name and displayName.
	Name string
	// Box is the table's range, header row included.
	Box sheet.Box
	// Header says the first row is the header row; without it the part
	// says headerRowCount="0".
	Header bool
	// Columns are the tableColumn names as stored (ColumnName).
	Columns []string
	// Style is tableStyleInfo@name; "" writes no name (a table without
	// a style).
	Style string
}

// tableXMLDecl is the declaration Excel writes on a table part.
const tableXMLDecl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n"

// TableXML returns the text of a new table part for t. The error is a
// name or column the writer cannot carry (not XML characters), or a
// column count that is not the range's width.
func TableXML(t TableSpec) (string, error) {
	if len(t.Columns) != t.Box.C2-t.Box.C1+1 {
		return "", fmt.Errorf("table: %d column names for %d columns", len(t.Columns), t.Box.C2-t.Box.C1+1)
	}
	ref := model.CellKey(t.Box.R1, t.Box.C1)
	if t.Box.R1 != t.Box.R2 || t.Box.C1 != t.Box.C2 {
		ref += ":" + model.CellKey(t.Box.R2, t.Box.C2)
	}
	var w splice.Writer
	w.Start("table")
	w.Attr("xmlns", t.NS)
	w.Attr("id", strconv.Itoa(t.ID))
	w.Attr("name", t.Name)
	w.Attr("displayName", t.Name)
	w.Attr("ref", ref)
	if !t.Header {
		w.Attr("headerRowCount", "0")
	}
	w.Attr("totalsRowShown", "0")
	if t.Header {
		w.Start("autoFilter")
		w.Attr("ref", ref)
		w.End()
	}
	w.Start("tableColumns")
	w.Attr("count", strconv.Itoa(len(t.Columns)))
	for i, c := range t.Columns {
		w.Start("tableColumn")
		w.Attr("id", strconv.Itoa(i+1))
		w.Attr("name", c)
		w.End()
	}
	w.End()
	w.Start("tableStyleInfo")
	if t.Style != "" {
		w.Attr("name", t.Style)
	}
	w.Attr("showFirstColumn", "0")
	w.Attr("showLastColumn", "0")
	w.Attr("showRowStripes", "1")
	w.Attr("showColumnStripes", "0")
	w.End()
	w.End()
	s, err := w.String()
	if err != nil {
		return "", err
	}
	return tableXMLDecl + s, nil
}

// ColumnName returns the tableColumn@name Excel stores for a header
// cell's text: the SpreadsheetML escape of the text (sml.EscapeX: a
// control character other than tab and line feed as _xHHHH_, a literal
// escape's "_" as _x005F_), with a line feed and a tab, which EscapeX
// keeps, written as _x000a_ and _x0009_: the lower-case form Excel
// writes for a header with a line break (corpus: "Handle_x000a_Bars"),
// since an attribute value cannot carry them through XML's whitespace
// normalisation.
func ColumnName(text string) string {
	s := sml.EscapeX(text)
	if !strings.ContainsAny(s, "\n\t") {
		return s
	}
	return strings.NewReplacer("\n", "_x000a_", "\t", "_x0009_").Replace(s)
}

// GeneratedColumns returns the column names Excel gives a table without
// a header row: Column1 to Columnn (an English Excel; corpus
// SingleCellTable.xlsx).
func GeneratedColumns(n int) []string {
	out := make([]string, n)
	for i := range out {
		out[i] = "Column" + strconv.Itoa(i+1)
	}
	return out
}

// HeaderCell is one header cell as table.add reads it: its column, and
// its text when it holds text (OK false for an empty cell, a number, a
// boolean, an error or a formula, Kind saying which).
type HeaderCell struct {
	Col  int
	Text string
	OK   bool
	Kind string
}

// CheckHeaders checks the header cells of a new table on sheetName, row
// row, columns c1..c2 (cells by column; a missing column is an empty
// cell): each must hold text that is not empty, and no two the same
// ignoring case (Excel's rule for column names). It returns the column
// names (ColumnName of each text), or a Rejection (operation_failed at
// at, detail "header Budget!B1") naming the first cell at fault.
func CheckHeaders(sheetName string, row, c1, c2 int, cells map[int]HeaderCell) ([]string, error) {
	names := make([]string, 0, c2-c1+1)
	seen := map[string]int{}
	for c := c1; c <= c2; c++ {
		at := model.Cell(sheetName, row, c)
		h, ok := cells[c]
		switch {
		case !ok || h.Kind == "empty":
			return nil, headerRefusal(at, "is empty; a header cell holds the column's name")
		case !h.OK:
			return nil, headerRefusal(at, "holds "+h.Kind+", not text; a header cell holds the column's name as text")
		case h.Text == "":
			return nil, headerRefusal(at, "holds empty text; a header cell holds the column's name")
		}
		k := casefold.Simple(h.Text)
		if prev, dup := seen[k]; dup {
			return nil, headerRefusal(at, "repeats the column name of "+model.Cell(sheetName, row, prev)+" (column names are unique, ignoring case)")
		}
		seen[k] = c
		names = append(names, ColumnName(h.Text))
	}
	return names, nil
}

// headerRefusal is the operation_failed at at for header cell at.
func headerRefusal(at, why string) *Rejection {
	return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "the header cell " + at + " " + why, Detail: "header " + at}
}

// TablePartsAdd returns the sheet's tableParts element (xml as
// Sheet.Element gives it, "" when there is none) with a tablePart for
// relationship rid appended and its count set to the number of parts.
// p is the worksheet's prefix for the main namespace ("" or "x:"); root
// the worksheet's start tag, whose relationships prefix the new
// tablePart uses (one is declared on it when neither root nor the
// element binds one).
func TablePartsAdd(xml, p, root, rid string) (string, error) {
	relPrefix, relNS := RelPrefix(root, xml)
	child := func(w *splice.Writer) {
		w.Start(p + "tablePart")
		if relPrefix == "" {
			w.Attr("xmlns:r", relNS)
			w.Attr("r:id", rid)
		} else {
			w.Attr(relPrefix+":id", rid)
		}
		w.End()
	}
	if xml == "" {
		var w splice.Writer
		w.Start(p + "tableParts")
		w.Attr("count", "1")
		child(&w)
		w.End()
		return w.String()
	}
	l, err := readTableParts(xml)
	if err != nil {
		return "", err
	}
	if l.root.Kind == xmlscan.EmptyTag {
		// <tableParts count="0"/> becomes a start and an end tag, its
		// other attributes kept.
		var w splice.Writer
		w.Start(l.root.Name(xml))
		for a := range xmlscan.Attrs(xml, l.root) {
			if a.Name(xml) != "count" {
				w.Attr(a.Name(xml), xmlscan.DecodeAttr(a.Raw(xml)))
			}
		}
		w.Attr("count", "1")
		child(&w)
		w.End()
		out, err := w.String()
		if err != nil {
			return "", err
		}
		return out + xml[l.root.End:], nil
	}
	var w splice.Writer
	child(&w)
	part, err := w.String()
	if err != nil {
		return "", err
	}
	return setTablePartsCount(xml[:l.contentEnd]+part+xml[l.contentEnd:], len(l.rids)+1)
}

// TablePartsRemove returns the sheet's tableParts element xml without
// the tablePart for relationship rid, its count set to what is left,
// or "" when none is. found is false when no tablePart names rid (xml
// is returned as it is).
func TablePartsRemove(xml, rid string) (out string, found bool, err error) {
	l, err := readTableParts(xml)
	if err != nil {
		return "", false, err
	}
	for i, r := range l.rids {
		if r != rid {
			continue
		}
		if len(l.rids) == 1 {
			return "", true, nil
		}
		s := l.spans[i]
		out, err = setTablePartsCount(xml[:s[0]]+xml[s[1]:], len(l.rids)-1)
		return out, true, err
	}
	return xml, false, nil
}

// tablePartsList is a tableParts element read: its start tag, where its
// content ends, and each tablePart's relationship id and span.
type tablePartsList struct {
	root       xmlscan.Token
	contentEnd int
	rids       []string
	spans      [][2]int
}

// readTableParts reads xml, one tableParts element (any prefix). A
// child other than tablePart, a tablePart without a prefixed id
// attribute, or bytes xmlscan cannot lex is an error.
func readTableParts(xml string) (tablePartsList, error) {
	var l tablePartsList
	root, err := xmlscan.Next(xml, 0)
	if err != nil {
		return l, err
	}
	if !root.IsElement() || root.Local(xml) != "tableParts" {
		return l, errors.New("table: not a tableParts element")
	}
	l.root, l.contentEnd = root, root.End
	if root.Kind == xmlscan.EmptyTag {
		return l, nil
	}
	for i := root.End; i < len(xml); {
		t, err := xmlscan.Next(xml, i)
		if err != nil {
			return l, err
		}
		switch t.Kind {
		case xmlscan.EndTag:
			l.contentEnd = t.Start
			return l, nil
		case xmlscan.StartTag, xmlscan.EmptyTag:
			if t.Local(xml) != "tablePart" {
				return l, fmt.Errorf("table: unexpected tableParts child %q", t.Name(xml))
			}
			end := t.End
			if t.Kind == xmlscan.StartTag {
				if _, end, err = xmlscan.ElementEnd(xml, t); err != nil {
					return l, err
				}
			}
			rid := ""
			for a := range xmlscan.Attrs(xml, t) {
				if n := a.Name(xml); strings.HasSuffix(n, ":id") {
					rid = a.Value(xml)
				}
			}
			if rid == "" {
				return l, errors.New("table: a tablePart without a relationship id")
			}
			l.rids = append(l.rids, rid)
			l.spans = append(l.spans, [2]int{t.Start, end})
			i = end
		default:
			i = t.End
		}
	}
	return l, errors.New("table: unclosed tableParts element")
}

// setTablePartsCount sets tableParts@count of xml to n (adding it when
// absent).
func setTablePartsCount(xml string, n int) (string, error) {
	root, err := xmlscan.Next(xml, 0)
	if err != nil {
		return "", err
	}
	tag, err := xmlscan.EditTag(xml, root, xmlscan.AttrEdit{Name: "count", Value: strconv.Itoa(n)})
	if err != nil {
		return "", err
	}
	return tag + xml[root.End:], nil
}

// ReadsTable reports whether formula src (as stored, no "=") refers to
// table name (ignoring case): a structured reference to it (T[Qty],
// T[#All], T[[#This Row],[Qty]]) or the name alone (T, a whole-table
// reference). A reference into another workbook ("[1]!T[Qty]") is not
// to it. inside says the formula is in the table itself, where a
// structured reference without a table name ([@Qty]) is to it too.
func ReadsTable(src, name string, inside bool) bool {
	if !inside && !strings.Contains(casefold.Simple(src), casefold.Simple(name)) {
		return false
	}
	for _, t := range formula.Lex(src) {
		text := t.Text
		switch t.Kind {
		case formula.StructRef:
			text, _, _ = strings.Cut(text, "[")
			if text == "" {
				if inside {
					return true
				}
				continue
			}
		case formula.Name:
		default:
			continue
		}
		pre, rest, ok := formula.SplitQualified(text)
		if ok && !pre.HasBook && strings.EqualFold(rest, name) {
			return true
		}
	}
	return false
}

// emptyTableParts returns base, a sheet's tableParts element as it was
// before the plan (ok when there was one), when it holds no tablePart
// (closedxml writes <x:tableParts count="0" />), else "": what is left
// when the last table of the sheet is deleted.
func emptyTableParts(base string, ok bool) string {
	if !ok {
		return ""
	}
	l, err := readTableParts(base)
	if err != nil || len(l.rids) > 0 {
		return ""
	}
	return base
}
