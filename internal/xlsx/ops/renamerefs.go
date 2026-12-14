package ops

import (
	"fmt"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// The rename kernels for formulas outside the worksheet's cells and its
// conditionalFormatting and dataValidations elements: pure.

// RenameTable rewrites a table part's text (xml, the whole part) for
// sheet old becoming name: each calculatedColumnFormula and
// totalsRowFormula (sheet.FormulaTexts' "table" kind) through
// formula.Rename. It returns the new text and the number of formulas
// changed; xml itself when none is.
func RenameTable(xml, old, name string) (string, int, error) {
	edits, err := formulaEdits("table", xml, 0, func(text string) (string, error) {
		return formula.Rename(text, old, name), nil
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
// Excel extensions) through formula.Rename, CDATA sections included
// (written back escaped). It returns the new bytes and the number of
// formulas changed; xml itself when none is. Errors: markup xmlscan
// cannot lex and unbalanced tags.
func RenameExtLst(xml, old, name string) (string, int, error) {
	var edits []xmlscan.Edit
	var stack []string // element names, for balance
	inF := 0           // depth of the innermost open f element, 0 for none
	for i := 0; i < len(xml); {
		t, err := xmlscan.Next(xml, i)
		if err != nil {
			return "", 0, err
		}
		switch t.Kind {
		case xmlscan.StartTag:
			stack = append(stack, t.Name(xml))
			if t.Local(xml) == "f" {
				inF = len(stack)
			}
		case xmlscan.EndTag:
			if len(stack) == 0 || stack[len(stack)-1] != t.Name(xml) {
				return "", 0, fmt.Errorf("rename extLst: mismatched tag")
			}
			if inF == len(stack) {
				inF = 0
			}
			stack = stack[:len(stack)-1]
		case xmlscan.Text, xmlscan.CData:
			if inF != 0 && inF == len(stack) {
				text := xml[t.Start:t.End]
				if t.Kind == xmlscan.CData {
					text = text[9 : len(text)-3]
				} else {
					text = xmlscan.DecodeText(text)
				}
				if changed := formula.Rename(text, old, name); changed != text {
					edits = append(edits, xmlscan.Edit{Start: t.Start, End: t.End, Text: xmlscan.EscapeText(changed)})
				}
			}
		}
		i = t.End
	}
	if len(stack) != 0 {
		return "", 0, fmt.Errorf("rename extLst: unclosed element")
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
