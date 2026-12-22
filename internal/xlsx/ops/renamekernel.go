package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// The rename kernel (chunk K13): pure.

// FormulaRename is one formula cell to rewrite for a sheet rename.
type FormulaRename struct {
	Row, Col int
	Text     string
}

// RenameInSheet returns the formula rewrites a worksheet (src its whole
// text) needs when sheet old becomes name: formula.Rename of every <f>
// text that changes; an *InvalidFormula (At the cell) for a formula
// RenameChecked refuses. A byte prefilter for old (nameInBytes) returns
// nothing at once when the sheet cannot mention it. Only cell formulas;
// the glue does defined names, CF and DV formulas, and hyperlink
// locations with RenameText.
func RenameInSheet(src, old, name string) ([]FormulaRename, error) {
	if !strings.Contains(src, "&") && !nameInBytes(src, old) {
		return nil, nil
	}
	var edits []FormulaRename
	_, err := sheet.Scan(src, sheet.ScanOptions{
		From: 1, To: formula.MaxRows,
		Row: func(row *sheet.Row) error {
			for _, cell := range row.Cells {
				if !cell.F.Present || cell.F.Text == "" {
					continue
				}
				text, ok := RenameChecked(cell.F.Text, old, name)
				if !ok {
					return &InvalidFormula{At: (formula.Cell{Row: cell.Row, Col: cell.Col}).String()}
				}
				if text != cell.F.Text {
					edits = append(edits, FormulaRename{Row: cell.Row, Col: cell.Col, Text: text})
				}
			}
			return nil
		},
	})
	if err != nil {
		return nil, err
	}
	return edits, nil
}

// RenameText is formula.Rename for a hyperlink location ("Budget!A1",
// "'Q1 Budget'!B2": a reference without "="), and for any stored
// formula text.
func RenameText(text, old, name string) string {
	return formula.Rename(text, old, name)
}

// InvalidFormula is the error a rename kernel returns for a formula that
// names the renamed sheet and does not lex cleanly (RenameChecked): At
// is where, when the kernel knows (a cell such as C1), else "".
type InvalidFormula struct{ At string }

// Error implements error.
func (e *InvalidFormula) Error() string {
	return "a formula that does not lex cleanly names the sheet " + e.At
}

// RenameChecked is formula.Rename of text for sheet old becoming name,
// with ok false when text does not lex cleanly (formula.Validate) and
// names old: in a token the rewrite changes, or anywhere in its bytes
// (bare or with apostrophes doubled, ignoring case), since a reference
// inside an invalid stretch would keep the old name. An invalid formula
// that does not name old is returned as it is.
func RenameChecked(text, old, name string) (string, bool) {
	out := formula.Rename(text, old, name)
	if formula.Validate(text) == nil {
		return out, true
	}
	if out != text {
		return "", false
	}
	if nameInBytes(text, old) {
		return "", false
	}
	return text, true
}

// nameInBytes reports whether sheet name old is anywhere in text, bare
// or with apostrophes doubled (as a quoted sheet prefix spells it),
// ignoring case as formula.Rename does (strings.EqualFold): the byte
// prefilter of RenameInSheet, and the conservative test for a formula
// that does not lex cleanly, where a reference inside an invalid stretch
// cannot be told from other text.
func nameInBytes(text, old string) bool {
	folded, key := casefold.Simple(text), casefold.Simple(old)
	return strings.Contains(folded, key) || strings.Contains(folded, strings.ReplaceAll(key, "'", "''"))
}

// mayNameSheet reports whether formula text may reference sheet old:
// a sheet prefix of this workbook naming it (namesSheet) when text lexes
// cleanly (formula.Validate), else old anywhere in its bytes
// (nameInBytes), the test RenameChecked refuses by.
func mayNameSheet(text, old string) bool {
	if formula.Validate(text) == nil {
		return namesSheet(text, old)
	}
	return nameInBytes(text, old)
}
