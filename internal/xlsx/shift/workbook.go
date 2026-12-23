package shift

import (
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// The references outside the edited sheet (kernel K9a: OtherSheet and DefinedName; Table is table.go, K9b;
// Guard is guard.go, K9c).
// Every function here is pure: it takes the bytes or texts it needs and
// returns the rewrite and its Stats, with no I/O and no shared state.
// Apply (chunk K9) reads the inputs through the edit layer and writes
// the outputs back.

// FormulaEdit is one formula cell of another sheet to rewrite: its new
// <f> text (stored form). A cell keeps its <f>'s type, ref and si, except
// with Plain: a member of a shared group that the edit takes apart becomes
// a plain formula, or with Shared a member of the shared group SI, its
// master when Ref (the group's cells) is set.
type FormulaEdit struct {
	Row, Col int
	Text     string
	Plain    bool
	Shared   bool
	SI       int
	Ref      string
}

// OtherSheet returns the formula rewrites another worksheet needs for e
// (src its whole text, sh.Own its name): a byte prefilter for e.Sheet's
// name (bare or quoted, ignoring case) returns nothing at once for a
// sheet that cannot reference it; otherwise one sheet.Scan finds every
// <f> with text and formula.Shift rewrites it; a shared group that reads
// e.Sheet is rewritten as a whole, by what each member reads
// (otherShared). Stats.RefErrors are the
// cells (A1, no sheet) that gained #REF!. A formula that does not lex
// cleanly (formula.Validate fails) and mentions the sheet's name is an
// *Unlexed naming the cell (unreadable_target, ruling C2).
func OtherSheet(src string, sh formula.Sheets, e formula.Edit) ([]FormulaEdit, Stats, error) {
	return otherSheet(src, sh, e, 0)
}

// otherSheet is OtherSheet, and errTooLarge when the shared formulas it
// takes apart need more than room bytes (checkRoom).
func otherSheet(src string, sh formula.Sheets, e formula.Edit, room int64) ([]FormulaEdit, Stats, error) {
	if !mayName(src, e.Sheet) {
		return nil, Stats{}, nil
	}
	name := casefold.Simple(e.Sheet)
	quoted := strings.ReplaceAll(name, "'", "''")
	var edits []FormulaEdit
	var stats Stats
	var shared otherShared
	_, err := sheet.Scan(src, sheet.ScanOptions{From: 1, To: formula.MaxRows, Row: func(row *sheet.Row) error {
		for _, cell := range row.Cells {
			shared.noteSI(&cell)
			text := cell.F.Text
			if text == "" {
				shared.addChild(&cell)
				continue
			}
			address := (formula.Cell{Row: cell.Row, Col: cell.Col}).String()
			if err := formula.Validate(text); err != nil {
				lowerText := casefold.Simple(text)
				if name == "" || strings.Contains(lowerText, name) || strings.Contains(lowerText, quoted) {
					u := cellFormula(sh.Own, formula.Cell{Row: cell.Row, Col: cell.Col})
					u.Text = text
					return &u
				}
				continue
			}
			if shared.addMaster(&cell, e.Sheet) {
				continue
			}
			out, refError, err := DefinedName(text, sh, e)
			if err != nil {
				return fmt.Errorf("formula at %s!%s: %w", sh.Own, address, err)
			}
			if out != text {
				edits = append(edits, FormulaEdit{Row: cell.Row, Col: cell.Col, Text: out})
				stats.Adjusted++
			}
			if refError {
				stats.RefErrors = append(stats.RefErrors, address)
			}
		}
		return nil
	}})
	if err != nil {
		return nil, Stats{}, err
	}
	return shared.rewrites(edits, stats, sh, e, room)
}

// DefinedName rewrites one definedName's stored formula for e (sh.Own
// the name's localSheetId sheet, "" for workbook scope): formula.Shift,
// and whether it gained #REF!.
func DefinedName(text string, sh formula.Sheets, e formula.Edit) (out string, refError bool, err error) {
	out, err = formula.Shift(text, sh, e)
	if err != nil {
		return "", false, err
	}
	return out, strings.Count(out, "#REF!") > strings.Count(text, "#REF!"), nil
}

// mayName is OtherSheet's byte prefilter: whether src may hold a
// reference to sheet (its name, bare or quoted, ignoring case, or an
// entity or character reference that could spell it).
func mayName(src, sheet string) bool {
	name := casefold.Simple(sheet)
	if name == "" || strings.Contains(src, "&") {
		return true
	}
	lower := casefold.Simple(src)
	return strings.Contains(lower, name) || strings.Contains(lower, strings.ReplaceAll(name, "'", "''"))
}

// OtherElements rewrites the formulas of another worksheet's
// conditionalFormatting or dataValidations elements (local; xml every
// occurrence's bytes in document order, as edit.Sheet.Element returns
// them) for e: on another sheet no cell moves, so the sqrefs stay and
// each formula text is shifted with sh (sh.Own the other sheet's name),
// which moves only its references to e.Sheet (RewriteFormulas).
func OtherElements(local, xml string, sh formula.Sheets, e formula.Edit) (string, Stats, error) {
	if !mayName(xml, e.Sheet) {
		return xml, Stats{}, nil
	}
	return RewriteFormulas(local, xml, func(text string) (string, error) {
		out, err := formula.Shift(text, sh, e)
		return out, unlexed(err, blockFormula(local, sh.Own), text)
	})
}

// RewriteFormulas rewrites every formula text of a worksheet's
// conditionalFormatting or dataValidations elements (local; xml every
// occurrence's bytes in document order, as edit.Sheet.Element returns
// them) with fn, their ranges kept: a rewrite of references to another
// sheet (OtherElements; ops' sheet.delete). Stats.Adjusted counts the
// texts changed; Stats.RefErrors are the first area of each block
// (a conditionalFormatting element, a dataValidation) whose formula
// gained #REF!, once per block. It returns xml itself when nothing
// changes; the bytes between the elements are kept.
func RewriteFormulas(local, xml string, fn func(text string) (string, error)) (string, Stats, error) {
	rewrite := func(text string, _ anchor) (string, error) { return fn(text) }
	var patches []xmlscan.Edit
	var stats Stats
	for pos := 0; pos < len(xml); {
		t, err := xmlscan.Next(xml, pos)
		if err != nil {
			return "", Stats{}, err
		}
		end := t.End
		if t.Kind == xmlscan.StartTag {
			if _, end, err = xmlscan.ElementEnd(xml, t); err != nil {
				return "", Stats{}, err
			}
		}
		if t.IsElement() && t.Local(xml) == local {
			out, st, err := rewriteSqXML(xml[t.Start:end], formula.Edit{}, local == "dataValidations", false, rewrite)
			if err != nil {
				return "", Stats{}, err
			}
			if out != xml[t.Start:end] {
				patches = append(patches, xmlscan.Edit{Start: t.Start, End: end, Text: out})
			}
			stats.Adjusted += st.Adjusted
			stats.RefErrors = append(stats.RefErrors, st.RefErrors...)
		}
		pos = end
	}
	if len(patches) == 0 {
		return xml, stats, nil
	}
	out, err := xmlscan.Apply(xml, patches)
	if err != nil {
		return "", Stats{}, err
	}
	return out, stats, nil
}

// ExtLst refuses the edited sheet's extension list (xml, its extLst
// element; sh.Own the sheet's name) when e would move a reference of
// one of its formulas (the xm:f of x14 conditional formats, validations
// and sparklines): their xm:sqref ranges would have to move too, which
// the tool does not do, so the structural list refuses x14 extension
// references on the edited sheet (ruling C9; another sheet's are
// rewritten by OtherExtLst). A formula that does not lex and may name e.Sheet is
// an *Unlexed, as in OtherSheet.
func ExtLst(xml string, sh formula.Sheets, e formula.Edit) error {
	if !mayName(xml, e.Sheet) && !strings.EqualFold(sh.Own, e.Sheet) {
		return nil
	}
	_, err := sheet.ExtLstFormulas(xml, func(text string) (string, error) {
		if formula.Validate(text) != nil {
			if mayName(text, e.Sheet) || strings.EqualFold(sh.Own, e.Sheet) {
				u := blockFormula("extLst", sh.Own)
				u.Text = text
				return "", &u
			}
			return text, nil
		}
		out, err := formula.Shift(text, sh, e)
		if err != nil {
			return "", err
		}
		if out != text {
			return "", &Refused{Construct: "an x14 extension reference on " + sh.Own}
		}
		return text, nil
	})
	return err
}

// blockFormula is the Unlexed of a formula in a worksheet element
// (local: conditionalFormatting, dataValidations or extLst) of sheet.
func blockFormula(local, sheet string) Unlexed {
	what := map[string]string{"conditionalFormatting": "a conditional format", "dataValidations": "a data validation", "extLst": "an x14 extension formula"}[local]
	return Unlexed{Target: model.SheetID(sheet), Where: what + " on " + sheet}
}
