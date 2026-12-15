package ops

import (
	"errors"
	"fmt"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// The rename kernels for formulas outside the worksheet's cells and its
// conditionalFormatting and dataValidations elements: pure.

// RenameTable rewrites a table part's text (xml, the whole part) for
// sheet old becoming name: each calculatedColumnFormula and
// totalsRowFormula (sheet.FormulaTexts' "table" kind) through
// RenameChecked, an *InvalidFormula for one it refuses. It returns the new text and the number of formulas
// changed; xml itself when none is.
func RenameTable(xml, old, name string) (string, int, error) {
	edits, err := formulaEdits("table", xml, 0, func(text string) (string, error) {
		out, ok := RenameChecked(text, old, name)
		if !ok {
			return "", &InvalidFormula{}
		}
		return out, nil
	})
	if err != nil || len(edits) == 0 {
		return xml, 0, err
	}
	out, err := xmlscan.Apply(xml, edits)
	if err != nil {
		return "", 0, err
	}
	return out, len(edits), nil
}

// RenameExtLst rewrites a worksheet's extLst element (xml, as
// edit.Sheet.Element returns it) for sheet old becoming name: the text
// of every element whose local name is f (xm:f, the formula of the x14
// conditional formats, data validations and sparklines and of the other
// Excel extensions; sheet.ExtLstFormulas) through RenameChecked, CDATA
// sections included (written back escaped); an *InvalidFormula for one
// it refuses. It returns the new bytes and the number of formulas
// changed; xml itself when none is. Errors: markup xmlscan cannot lex
// and unbalanced tags.
func RenameExtLst(xml, old, name string) (string, int, error) {
	edits, err := sheet.ExtLstFormulas(xml, func(text string) (string, error) {
		changed, ok := RenameChecked(text, old, name)
		if !ok {
			return "", &InvalidFormula{}
		}
		return changed, nil
	})
	var bad *InvalidFormula
	if errors.As(err, &bad) {
		return "", 0, err
	}
	if err != nil {
		return "", 0, fmt.Errorf("rename %w", err)
	}
	if len(edits) == 0 {
		return xml, 0, nil
	}
	out, err := xmlscan.Apply(xml, edits)
	if err != nil {
		return "", 0, err
	}
	return out, len(edits), nil
}

// errNamesSheet stops ExtLstNamesSheet's walk at the first formula that
// may reference the sheet.
var errNamesSheet = errors.New("an extLst formula names the sheet")

// ExtLstNamesSheet reports whether a worksheet's extLst element (xml,
// as edit.Sheet.Element returns it) has an f formula (sheet.ExtLstFormulas,
// CDATA included) that may reference sheet old (mayNameSheet: a parsed
// sheet prefix, or old in the bytes of a formula that does not lex).
// When the markup itself cannot be walked it falls back to old anywhere
// in xml (nameInBytes), since what it names is unknown.
func ExtLstNamesSheet(xml, old string) bool {
	_, err := sheet.ExtLstFormulas(xml, func(text string) (string, error) {
		if mayNameSheet(text, old) {
			return "", errNamesSheet
		}
		return text, nil
	})
	switch {
	case err == nil:
		return false
	case errors.Is(err, errNamesSheet):
		return true
	default:
		return nameInBytes(xml, old)
	}
}
