package read

import (
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// validations returns the entries of the sheet's data validations (the
// dataValidations element at the Index's span of text) that have a
// cell in rows r1..r2, columns c1..c2, each at its whole sqref, in
// document order. Left out, each with a NoteValidation note: a
// validation whose sqref does not parse, whose type, operator or error
// style is not a value of its schema enumeration, or that holds markup
// the tool does not model (Validation.Opaque); every validation of the
// extension list (x14) that meets the rectangle, which is read-only;
// and every validation when the element cannot be read or the sheet
// has more than one. The second result holds each entry's areas, for
// the read's cut.
func (b *Book) validations(sh *SheetInfo, text string, ix *sheet.Index, r1, c1, r2, c2 int) ([]ValidationEntry, [][]sheet.Box) {
	out := []ValidationEntry{}
	var areas [][]sheet.Box
	spans, exts := ix.ValidationSpans()
	rect := sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}
	id := model.SheetID(sh.Name)
	switch {
	case len(spans) > 1:
		b.Notes.Add(model.NoteValidation, id, "the sheet has more than one dataValidations element; its data validations are left out")
	case len(spans) == 1:
		list, err := sheet.ReadValidations(text[spans[0][0]:spans[0][1]])
		if err != nil {
			b.Notes.Add(model.NoteValidation, id, "the sheet's data validations cannot be read; they are left out")
			break
		}
		for _, v := range list.Items {
			if !v.AreasOK {
				b.Notes.Add(model.NoteValidation, id, "a data validation whose range does not parse is left out")
				continue
			}
			if !meets(v.Areas, rect) {
				continue
			}
			at := SqrefAt(sh.Name, v.Areas)
			e, ok := validationEntry(at, v)
			switch {
			case v.Opaque:
				b.Notes.Add(model.NoteValidation, at, "the data validation holds markup the tool does not model (such as an x12ac:list); it is left out")
			case !ok:
				b.Notes.Add(model.NoteValidation, at, "the data validation's type, operator or error style is not a schema value; it is left out")
			default:
				out = append(out, e)
				areas = append(areas, v.Areas)
			}
		}
	}
	for _, x := range exts {
		sqrefs, err := sheet.X14ValidationSqrefs(text[x[0]:x[1]])
		if err != nil {
			continue // the sheet scanned, so this does not happen
		}
		for _, sq := range sqrefs {
			boxes, ok := sheet.SqrefBoxes(sq)
			if !ok {
				b.Notes.Add(model.NoteValidation, id, "an extension-list (x14) data validation is read-only and left out")
				continue
			}
			if meets(boxes, rect) {
				b.Notes.Add(model.NoteValidation, SqrefAt(sh.Name, boxes), "an extension-list (x14) data validation, such as a list from another sheet in an Excel 2010 file, is read-only and left out")
			}
		}
	}
	return out, areas
}

// meets reports whether any of boxes shares a cell with rect.
func meets(boxes []sheet.Box, rect sheet.Box) bool {
	for _, a := range boxes {
		if a.Meets(rect) {
			return true
		}
	}
	return false
}

// SqrefAt is the address read shows for a validation's areas on sheet:
// the first area sheet-qualified and each other one after a space,
// unqualified and without "$" ("Budget!A1:A10 C1 D2:E3"), the form
// range.set_validation takes in at.
func SqrefAt(sheetName string, areas []sheet.Box) string {
	return formula.SheetPrefix(sheetName, "") + sheet.SqrefText(areas)
}

// validationEntry converts v to its entry at at: enumerations through
// sheet.ShownEnum (an absent type is "none", the schema default),
// formulas as "=" and formula.Display of the stored text, a list
// formula ListFormula writes as items, texts and true booleans as
// stored. False when an enumerated value is not a schema value.
func validationEntry(at string, v sheet.Validation) (ValidationEntry, bool) {
	e := ValidationEntry{At: at, AllowBlank: v.AllowBlank, ShowDropDown: v.ShowDropDown, ShowInputMessage: v.ShowInputMessage, ShowErrorMessage: v.ShowErrorMessage}
	var ok bool
	typ := v.Type
	if typ == "" {
		typ = "none"
	}
	if e.Type, ok = sheet.ShownEnum(sheet.TypeEnum, typ); !ok {
		return e, false
	}
	if v.Operator != "" {
		if e.Operator, ok = sheet.ShownEnum(sheet.OperatorEnum, v.Operator); !ok {
			return e, false
		}
	}
	var style string
	if v.ErrorStyle != "" {
		if style, ok = sheet.ShownEnum(sheet.ErrorStyleEnum, v.ErrorStyle); !ok {
			return e, false
		}
	}
	if items, ok := sheet.ListItems(v.Formula1); ok && typ == "list" {
		e.Items = items
	} else if v.Formula1 != "" {
		e.Formula1 = "=" + formula.Display(v.Formula1)
	}
	if v.Formula2 != "" {
		e.Formula2 = "=" + formula.Display(v.Formula2)
	}
	if v.PromptTitle != "" || v.Prompt != "" {
		e.Prompt = &ValidationPrompt{Title: v.PromptTitle, Text: v.Prompt}
	}
	if style != "" || v.ErrorTitle != "" || v.Error != "" {
		e.Error = &ValidationAlert{Style: style, Title: v.ErrorTitle, Text: v.Error}
	}
	return e, true
}
