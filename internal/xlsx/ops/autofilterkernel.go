package ops

import (
	"slices"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// The sheet filter's kernels (range.set_auto_filter and
// range.delete_auto_filter): strings and values in, strings out.

// sheetAutoFilter returns the sheet's autoFilter element as the overlay
// leaves it, read (sheet.ReadAutoFilter), and whether there is one. An
// element that cannot be read (two of them, a missing ref, markup that
// does not lex) is unreadable_target at at.
func sheetAutoFilter(s *edit.Sheet) (string, sheet.AutoFilter, bool, error) {
	xml, present, err := s.Element("autoFilter")
	if err != nil || !present {
		return xml, sheet.AutoFilter{}, false, FromEdit(err, "at")
	}
	f, err := sheet.ReadAutoFilter(xml)
	if err != nil {
		return "", sheet.AutoFilter{}, false, &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " cannot be edited safely", Detail: "its autoFilter cannot be read: " + err.Error()}
	}
	return xml, f, true, nil
}

// filterAt is the address of f's range on sheetName, or the sheet's
// address when the range does not parse.
func filterAt(sheetName string, f sheet.AutoFilter) string {
	if !f.RefOK {
		return model.SheetID(sheetName)
	}
	return model.Area(sheetName, f.Box.R1, f.Box.C1, f.Box.R2, f.Box.C2)
}

// filterCriteriaRefusal is the operation_failed (path at, detail
// "auto_filter Budget!A1:C10") for a filter with criteria that would be
// moved or removed (verb): the rows they hide stay hidden and cannot
// be told from rows hidden by hand.
func filterCriteriaRefusal(sheetName string, f sheet.AutoFilter, verb string) *Rejection {
	at := filterAt(sheetName, f)
	return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "the sheet's filter at " + at + " has criteria, which hide rows; a filter with criteria is not " + verb + " (clear its criteria in Excel first)", Detail: "auto_filter " + at}
}

// planFilterColumns converts a plan's columns to the form
// sheet.ShowAutoFilter gives (a letter that is not a column is column
// 0; the rules refuse it first).
func planFilterColumns(cols []FilterColumn) []sheet.ShownColumn {
	out := make([]sheet.ShownColumn, 0, len(cols))
	for _, c := range cols {
		n, _ := formula.ColumnIndex(c.Column)
		s := sheet.ShownColumn{Col: n, Values: c.Values, Blank: derefBool(c.Blank), And: derefBool(c.And)}
		for _, cf := range c.Custom {
			s.Custom = append(s.Custom, sheet.ShownCustom{Operator: cf.Operator, Value: cf.Value})
		}
		out = append(out, s)
	}
	return out
}

// SameFilterColumns reports whether a and b are the same columns with
// the same criteria, in the same order (a nil and an empty list of
// values or conditions are the same).
func SameFilterColumns(a, b []sheet.ShownColumn) bool {
	return slices.EqualFunc(a, b, func(x, y sheet.ShownColumn) bool {
		return x.Col == y.Col && x.Blank == y.Blank && x.And == y.And && slices.Equal(x.Values, y.Values) && slices.Equal(x.Custom, y.Custom)
	})
}

// FilterDatabaseText is the stored formula of the _xlnm._FilterDatabase
// name for a filter at box on sheetName, as Excel writes it: absolute,
// sheet-qualified, an area even for one cell (Budget!$A$1:$C$10).
func FilterDatabaseText(sheetName string, box sheet.Box) string {
	abs := func(r, c int) string { return "$" + formula.ColumnName(c) + "$" + strconv.Itoa(r) }
	return formula.SheetPrefix(sheetName, "") + abs(box.R1, box.C1) + ":" + abs(box.R2, box.C2)
}

// MovedAutoFilter returns the autoFilter element for a filter at box:
// with no current filter (present false) a new <autoFilter ref/> in the
// sheet's prefix; otherwise the current element's start tag with its
// ref replaced and its other attributes kept (an xr:uid), and no
// children: button settings and the sort state are of the old range.
// cur is the current filter read from xml.
func MovedAutoFilter(xml string, present bool, cur sheet.AutoFilter, prefix string, box sheet.Box) (string, error) {
	ref := sheet.SqrefText([]sheet.Box{box})
	if !present {
		var wr splice.Writer
		wr.Start(prefix + "autoFilter")
		wr.Attr("ref", ref)
		wr.End()
		return wr.String()
	}
	tag, err := xmlscan.EditTag(xml, cur.Root, xmlscan.AttrEdit{Name: "ref", Value: ref})
	if err != nil {
		return "", err
	}
	edits := []xmlscan.Edit{{Start: cur.Root.Start, End: cur.Root.End, Text: tag}}
	if cur.Root.Kind == xmlscan.StartTag {
		contentEnd, _, err := xmlscan.ElementEnd(xml, cur.Root)
		if err != nil {
			return "", err
		}
		edits = append(edits, xmlscan.Edit{Start: cur.Root.End, End: contentEnd})
	}
	return xmlscan.Apply(xml, edits)
}
