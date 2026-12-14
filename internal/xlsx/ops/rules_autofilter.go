package ops

import (
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// range.set_auto_filter's and range.delete_auto_filter's rules. The
// operators are the generated SpreadsheetML schema's
// (ST_FilterOperator), in snake_case (sheet.ShownEnums).

// filterOperators are ST_FilterOperator's values in snake_case.
var filterOperators = sheet.ShownEnums(sheet.FilterOperatorEnum)

// anyFilterColumn reports whether bad holds for one of o's columns.
func anyFilterColumn(o *RangeSetAutoFilter, bad func(c *FilterColumn) bool) bool {
	for i := range o.Columns {
		if bad(&o.Columns[i]) {
			return true
		}
	}
	return false
}

// columnIn reports whether letter is a column of o's range.
func columnIn(o *RangeSetAutoFilter, letter string) bool {
	n, ok := formula.ColumnIndex(letter)
	return ok && n >= o.At.C1 && n <= o.At.C2
}

// setAutoFilterRules are range.set_auto_filter's rules.
var setAutoFilterRules = []Rule{
	rule("at must be a cell or an area, not whole rows or columns", "at",
		func(o *RangeSetAutoFilter) bool { return o.At.Kind != formula.Cells },
		`{"op":"range.set_auto_filter","at":"Budget!A:C"}`),
	rule("each column must be a column letter inside at", "columns",
		func(o *RangeSetAutoFilter) bool {
			return anyFilterColumn(o, func(c *FilterColumn) bool { return !columnIn(o, c.Column) })
		},
		`{"op":"range.set_auto_filter","at":"Budget!A1:C10","columns":[{"column":"D","values":["East"]}]}`),
	rule("a column must not be given twice", "columns",
		func(o *RangeSetAutoFilter) bool {
			var seen []string
			return anyFilterColumn(o, func(c *FilterColumn) bool {
				dup := slices.Contains(seen, c.Column)
				seen = append(seen, c.Column)
				return dup
			})
		},
		`{"op":"range.set_auto_filter","at":"Budget!A1:C10","columns":[{"column":"B","values":["East"]},{"column":"B","values":["West"]}]}`),
	rule("a column has values (with blank) or custom (with and), not both, and at least one of them", "columns",
		func(o *RangeSetAutoFilter) bool {
			return anyFilterColumn(o, func(c *FilterColumn) bool {
				values := c.Values != nil || c.Blank != nil
				custom := c.Custom != nil || c.And != nil
				return values == custom
			})
		},
		`{"op":"range.set_auto_filter","at":"Budget!A1:C10","columns":[{"column":"B"}]}`),
	rule("custom has one or two conditions", "columns",
		func(o *RangeSetAutoFilter) bool {
			return anyFilterColumn(o, func(c *FilterColumn) bool { return c.Custom != nil && (len(c.Custom) == 0 || len(c.Custom) > 2) })
		},
		`{"op":"range.set_auto_filter","at":"Budget!A1:C10","columns":[{"column":"B","custom":[]}]}`),
	rule("a condition's operator must be one of "+strings.Join(filterOperators, ", "), "columns",
		func(o *RangeSetAutoFilter) bool {
			return anyFilterColumn(o, func(c *FilterColumn) bool {
				for _, cf := range c.Custom {
					if !slices.Contains(filterOperators, cf.Operator) {
						return true
					}
				}
				return false
			})
		},
		`{"op":"range.set_auto_filter","at":"Budget!A1:C10","columns":[{"column":"B","custom":[{"operator":"lessThan","value":"5"}]}]}`),
}

// deleteAutoFilterRules are range.delete_auto_filter's rules (none: any
// range or sheet is accepted).
var deleteAutoFilterRules = []Rule{}
