package ops

import "github.com/jhnoel/documentdriver/internal/xlsx/formula"

// table.add's and table.delete's rules. A table's name follows the
// defined-name rules (validDefinedName), as Excel's does.
var (
	tableAddRules = []Rule{
		rule("at must be a cell or an area, not whole rows or columns", "at",
			func(o *TableAdd) bool { return o.At.Kind != formula.Cells },
			`{"op":"table.add","at":"Budget!A:C","name":"Sales"}`),
		rule("a name starts with a letter, _ or \\, has letters, digits, _, . and \\ after, is not a cell reference (A1, R1C1) and is at most 255 characters", "name",
			func(o *TableAdd) bool { return !validDefinedName(o.Name) },
			`{"op":"table.add","at":"Budget!A1:C10","name":"A1"}`),
		rule("a table with a header row has at least two rows: the header and a data row", "at",
			func(o *TableAdd) bool { return (o.Header == nil || *o.Header) && o.At.R1 == o.At.R2 },
			`{"op":"table.add","at":"Budget!A1:C1","name":"Sales"}`),
		rule("style must be a non-empty text without control characters", "style",
			func(o *TableAdd) bool { return o.Style != nil && !linkText(*o.Style) },
			`{"op":"table.add","at":"Budget!A1:C10","name":"Sales","style":""}`),
	}
	// tableDeleteRules are table.delete's rules (none: any table address
	// is accepted).
	tableDeleteRules = []Rule{}
)
