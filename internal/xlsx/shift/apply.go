package shift

import (
	"errors"
	"fmt"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// Refused is a structural edit refused because it would cut or move a
// construct the tool cannot adjust (operation_failed; decision 12).
type Refused struct {
	// Construct names it as the contract's detail does ("a multi-cell
	// array formula at Budget!B2:B5", "a pivot table on Budget").
	Construct string
}

// Error implements error.
func (r *Refused) Error() string { return "the edit would cut or move " + r.Construct }

// Report is what Apply did.
type Report struct {
	// Adjusted is the number of formulas rewritten, by sheet name (the
	// edited sheet included when any of its formulas changed; a sheet
	// with none is left out, the edited sheet always in).
	Adjusted map[string]int
	// RefErrors are the cells ("Budget!B2"), conditional formatting and
	// validation blocks (their first area, "Budget!A1:C3") and names
	// ("name:Tax") a delete turned into #REF! (the ref-error hazard).
	RefErrors []string
	// Tables are the tables of the edited sheet whose part the edit
	// rewrote, by name, in the sheet's order (Workspace.Tables, read's
	// order). Every ref a table part holds lies inside table@ref, so a
	// rewrite always moves or grows table@ref: read shows each one
	// differently.
	Tables []string
	// Names are the defined names whose text the edit rewrote, by
	// address ("name:Tax", "name:Budget!Local"), in the workbook's
	// order (read's order).
	Names []string
}

// Apply performs e (formula.Edit: Sheet, Kind, At, Count) on ws (chunk
// 10). It is the imperative shell over the pure rewrites: it reads the
// inputs through the edit layer, computes every rewrite first (Guard
// over Parts; ChartRange over every chart; SheetData and Element over the edited sheet's
// Sheet.Pieces, and ExtLst over its extLst; OtherSheet over each other
// worksheet's text, OtherElements over its conditionalFormatting and
// dataValidations and OtherExtLst over its extLst (their formulas may
// name the edited sheet), Released when it needs nothing; DefinedName
// over each definedName; Table over
// each table part of the sheet), and only when none refused writes them:
// Sheet.SetPieces, Sheet.SetFormulaText per FormulaEdit (masters stay
// shared; Sheet.SetFormula for a Plain one) and Sheet.SetElement per rewritten element, the definedNames'
// text (SetDefinedNameTexts, one call for all of them) and the table parts (SetPartText). It
// marks values and formulas (Sheet.SetText does). The glue in
// ops/structural.go records the edit in Env.Shifted. Errors are *Refused, *edit.Unreadable,
// edit.ErrNotFound (the sheet) or a bug.
//
// Another worksheet that cannot be edited is left alone when its text
// holds no reference the edit moves (Workspace.LeavesAlone, contract
// §10); otherwise its *edit.Unreadable stops the edit.
//
// The edit must stay inside the grid: an insert that would push a cell
// holding a value or a formula past row 1,048,576 (column XFD) refuses
// (*Refused "a cell past row 1,048,576"), as does any reference
// formula.Shift refuses; formatting alone pushed past it goes (ruling
// C7: a cols run, a row's attributes, a cell with only a style). A
// formula the shift must rewrite that does not lex is *edit.Unreadable
// (ruling C2).
func Apply(ws *edit.Workspace, e formula.Edit) (Report, error) {
	s, err := ws.Sheet(e.Sheet)
	if err != nil {
		return Report{}, err
	}
	e.Sheet = s.Name()
	order := ws.Order()
	if err := guardParts(ws, s, e); err != nil {
		return Report{}, shiftError(err, e.Sheet)
	}
	if err := guardCharts(ws, e); err != nil {
		return Report{}, shiftError(err, e.Sheet)
	}
	pieces, err := s.Pieces()
	if err != nil {
		return Report{}, err
	}
	report := Report{Adjusted: map[string]int{e.Sheet: 0}}
	addStats := func(name string, stats Stats) {
		if stats.Adjusted != 0 {
			report.Adjusted[name] += stats.Adjusted
		}
		for _, cell := range stats.RefErrors {
			report.RefErrors = append(report.RefErrors, formula.SheetPrefix(name, "")+cell)
		}
	}
	// held is what the sheet holds past its grid after e (ruling B52):
	// moved through e (back is what e brings inside the grid again), and
	// what e itself pushes past the grid added.
	held := cloneHeld(s.Held())
	back, err := moveHeld(held, e)
	if err != nil {
		return Report{}, shiftError(err, e.Sheet)
	}
	sdPiece, colsPiece := -1, -1
	for i := range pieces {
		p := &pieces[i]
		if p.Local == "" {
			continue
		}
		var out string
		var stats Stats
		var pushed *edit.Held
		switch p.Local {
		case "sheetData":
			sdPiece = i
			out, stats, pushed, err = sheetDataHeld(p.XML, formula.Sheets{Own: e.Sheet, Order: order}, e, ws.Room())
		case "cols":
			colsPiece = i
			out, pushed, err = shiftCols(p.XML, e, true)
		default:
			out, stats, err = Element(p.Local, p.XML, formula.Sheets{Own: e.Sheet, Order: order}, e)
		}
		addHeld(held, pushed)
		if err == nil && p.Local == "extLst" {
			err = ExtLst(p.XML, formula.Sheets{Own: e.Sheet, Order: order}, e)
		}
		if errors.Is(err, errTooLarge) {
			return Report{}, &TooLarge{Part: s.PartName(), Room: ws.Room()}
		}
		if err != nil {
			return Report{}, shiftError(err, e.Sheet)
		}
		p.XML = out
		addStats(e.Sheet, stats)
	}
	newCols, later, err := restoreHeld(pieces, sdPiece, colsPiece, back, held)
	if err != nil {
		return Report{}, shiftError(err, e.Sheet)
	}
	type sheetEdits struct {
		name  string
		edits []FormulaEdit
		// elems are the rewritten conditionalFormatting and
		// dataValidations elements, by local name.
		elems map[string]string
	}
	var others []sheetEdits
	for _, ref := range ws.Sheets() {
		if strings.EqualFold(ref.Name, e.Sheet) || ref.Kind != edit.KindWorksheet {
			continue
		}
		other, err := ws.Sheet(ref.Name)
		if err != nil {
			// A sheet that cannot be edited but holds no reference the
			// edit moves is left alone (contract §10).
			if ws.LeavesAlone(ref.Name, err, func(text string) bool {
				out, err := formula.Shift(text, formula.Sheets{Own: ref.Name, Order: order}, e)
				return err != nil || out != text
			}) {
				continue
			}
			return Report{}, err
		}
		text, err := other.Text()
		if err != nil {
			return Report{}, err
		}
		sh := formula.Sheets{Own: ref.Name, Order: order}
		edits, stats, err := otherSheet(text, sh, e, ws.Room())
		if errors.Is(err, errTooLarge) {
			return Report{}, &TooLarge{Part: other.PartName(), Room: ws.Room()}
		}
		if err != nil {
			return Report{}, shiftError(err, e.Sheet)
		}
		addStats(ref.Name, stats)
		elems, err := otherElements(other, sh, e, addStats)
		if err != nil {
			return Report{}, err
		}
		if len(edits) > 0 || len(elems) > 0 {
			others = append(others, sheetEdits{ref.Name, edits, elems})
		}
		ws.Release(ref.Name)
	}
	names, err := ws.DefinedNames()
	if err != nil {
		return Report{}, err
	}
	nameTexts := make([]string, len(names))
	for i, name := range names {
		var refError bool
		nameTexts[i], refError, err = DefinedName(name.Text, formula.Sheets{Own: name.Sheet, Order: order}, e)
		if err != nil {
			id := model.NameID(name.Sheet, name.Name)
			return Report{}, shiftError(unlexed(err, Unlexed{Target: id, Where: id}, name.Text), e.Sheet)
		}
		if refError {
			report.RefErrors = append(report.RefErrors, model.NameID(name.Sheet, name.Name))
		}
	}
	tables, err := ws.Tables(e.Sheet)
	if err != nil {
		return Report{}, err
	}
	tableTexts := make([]string, len(tables))
	for i, table := range tables {
		text, err := ws.PartText(table.Part)
		if err != nil {
			return Report{}, err
		}
		tableTexts[i], err = Table(text, e)
		if err != nil {
			return Report{}, shiftError(err, e.Sheet)
		}
		if tableTexts[i] != text {
			report.Tables = append(report.Tables, table.Name)
		}
	}
	if err := s.SetPieces(pieces); err != nil {
		return Report{}, err
	}
	if newCols != "" {
		if err := s.SetElement("cols", newCols); err != nil {
			return Report{}, err
		}
	}
	if err := putBackLater(s, later); err != nil {
		return Report{}, err
	}
	s.SetHeld(held)
	for _, other := range others {
		sheet, err := ws.Sheet(other.name)
		if err != nil {
			return Report{}, err
		}
		for _, f := range other.edits {
			set := sheet.SetFormulaText
			if f.Plain || f.Shared {
				set = func(row, col int, text string) error {
					n := &edit.Formula{Text: text}
					if f.Shared {
						n.Type, n.SI, n.HasSI, n.Ref = "shared", f.SI, true, f.Ref
					}
					return sheet.SetFormula(row, col, n)
				}
			}
			if err := set(f.Row, f.Col, f.Text); err != nil {
				return Report{}, err
			}
		}
		for _, local := range slices.Sorted(maps.Keys(other.elems)) {
			if err := sheet.SetElement(local, other.elems[local]); err != nil {
				return Report{}, err
			}
		}
	}
	var nameEdits []edit.NameText
	for i, name := range names {
		if nameTexts[i] != name.Text {
			nameEdits = append(nameEdits, edit.NameText{Index: i, Text: nameTexts[i]})
			if name.LocalID >= -1 {
				// A name in no scope (an invalid localSheetId) has no address.
				report.Names = append(report.Names, model.NameID(name.Sheet, name.Name))
			}
		}
	}
	if len(nameEdits) > 0 {
		if err := ws.SetDefinedNameTexts(nameEdits); err != nil {
			return Report{}, err
		}
		ws.MarkValues()
	}
	for i, table := range tables {
		if err := ws.SetPartText(table.Part, tableTexts[i]); err != nil {
			return Report{}, err
		}
	}
	return report, nil
}

// otherElements computes the rewrites another worksheet s needs for e
// outside its cells (sh.Own its name): the formulas of its conditional
// formatting and data validations (OtherElements) and of its extension
// list (OtherExtLst: x14 conditional formats, validations and
// sparklines, ruling C9), by local name, only those that change, with
// their stats given to addStats. It writes nothing.
func otherElements(s *edit.Sheet, sh formula.Sheets, e formula.Edit, addStats func(string, Stats)) (map[string]string, error) {
	var elems map[string]string
	for _, local := range []string{"conditionalFormatting", "dataValidations", "extLst"} {
		xml, present, err := s.Element(local)
		if err != nil {
			return nil, err
		}
		if !present {
			continue
		}
		var out string
		var stats Stats
		if local == "extLst" {
			out, stats, err = OtherExtLst(xml, sh, e)
		} else {
			out, stats, err = OtherElements(local, xml, sh, e)
		}
		if err != nil {
			return nil, shiftError(err, e.Sheet)
		}
		addStats(sh.Own, stats)
		if out != xml {
			if elems == nil {
				elems = map[string]string{}
			}
			elems[local] = out
		}
	}
	return elems, nil
}

// shiftError translates a kernel's error: an *Unlexed formula is the
// op's unreadable target (*edit.Unreadable naming what holds it, ruling
// C2); any other formula rewrite refusal is a structural refusal; a Refused or an edit.Unreadable stays; any other
// is content of the sheet's parts the kernel cannot read (a malformed
// sqref, a VML drawing that is not well formed), which the shift cannot
// adjust safely: the op's own target is unreadable (contract §10), never
// an internal error.
func shiftError(err error, sheet string) error {
	var unlexed *Unlexed
	if errors.As(err, &unlexed) {
		return &edit.Unreadable{Target: unlexed.Target, Detail: unlexed.Error()}
	}
	var refusal *formula.Refusal
	if errors.As(err, &refusal) {
		return &Refused{Construct: "a reference (" + refusal.Reason + ")"}
	}
	var r *Refused
	var u *edit.Unreadable
	if errors.As(err, &r) || errors.As(err, &u) {
		return err
	}
	return &edit.Unreadable{Target: model.SheetID(sheet), Detail: err.Error()}
}

// guardParts checks each relationship separately, including multiple drawings.
func guardParts(ws *edit.Workspace, s *edit.Sheet, e formula.Edit) error {
	for _, source := range []string{s.PartName(), ws.WorkbookPart()} {
		rels, err := ws.Package().Rels(source)
		if err != nil {
			return &edit.Unreadable{Target: model.SheetID(s.Name()), Detail: "relationships cannot be read: " + err.Error()}
		}
		for _, rel := range rels.All() {
			var p Parts
			if source == s.PartName() && ctypes.Is(rel.Type, ctypes.RelPivotTable) {
				p.SheetRelTypes = []string{ctypes.RelPivotTable}
			}
			kind := 0
			if source == s.PartName() {
				switch {
				case ctypes.Is(rel.Type, ctypes.RelDrawing):
					kind = 1
				case ctypes.Is(rel.Type, ctypes.RelVmlDrawing):
					kind = 2
				case ctypes.Is(rel.Type, ctypes.RelComments):
					kind = 3
				case strings.HasSuffix(rel.Type, "/threadedComment"):
					kind = 4
				}
			} else {
				switch {
				case ctypes.Is(rel.Type, ctypes.RelPivotCacheDefinition):
					kind = 5
				case ctypes.Is(rel.Type, ctypes.RelExternalLink):
					kind = 6
				}
			}
			if kind != 0 && !rel.External() {
				part, err := rels.TargetPart(rel)
				if err != nil {
					return fmt.Errorf("resolve guard relationship: %w", err)
				}
				text, err := ws.PartText(part)
				if err != nil {
					return err
				}
				switch kind {
				case 1:
					p.Drawing = text
				case 2:
					p.VML = text
				case 3:
					p.Comments = text
				case 4:
					p.ThreadedComments = text
				case 5:
					p.PivotCaches = []string{text}
				case 6:
					p.ExternalLinks = []string{text}
				}
			}
			if err := Guard(p, e.Sheet, e); err != nil {
				return err
			}
		}
	}
	return nil
}
