package ops

import (
	"errors"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// SheetDelete is sheet.delete.
type SheetDelete struct {
	At SheetAddress `json:"at" doc:"The sheet to delete: sheet:Budget, or $name."`
}

// opSheetDelete is sheet.delete's entry in the operation table.
var opSheetDelete = OpDef{
	Name: "sheet.delete", New: func() Spec { return &SheetDelete{} },
	Summary: "Deletes a sheet with its drawings, charts, comments and tables; references to it on other sheets and in defined names become #REF!, and its own defined names go.",
	Rules:   sheetDeleteRules,
	Adjusts: deleteAdjusts, Refuses: deleteRefuses,
}

// ownedKinds are the content types of the parts a deleted sheet may take
// with it. A part of any other type (a pivot table, a slicer, a
// timeline, anything unknown) refuses the delete: what else reads it is
// not modelled.
var ownedKinds = []string{
	ctypes.CTSpreadsheetmlWorksheet, ctypes.CTSpreadsheetmlChartsheet, ctypes.CTSpreadsheetmlDialogsheet,
	ctypes.CTDrawing, ctypes.CTDrawingmlChart, ctypes.CTDrawingmlChartshapes,
	ctypes.CTMsOfficeChartstyle, ctypes.CTMsOfficeChartcolorstyle, ctypes.CTMsOfficeChartex,
	ctypes.CTDrawingmlDiagramColors, ctypes.CTDrawingmlDiagramData, ctypes.CTDrawingmlDiagramLayout,
	ctypes.CTDrawingmlDiagramStyle, ctypes.CTMsOfficeDrawingmlDiagramDrawing,
	ctypes.CTVmlDrawing, ctypes.CTSpreadsheetmlComments, ctypes.CTSpreadsheetmlTable,
	ctypes.CTSpreadsheetmlQueryTable, ctypes.CTSpreadsheetmlTableSingleCells,
	ctypes.CTSpreadsheetmlPrinterSettings, ctypes.CTOleObject,
	ctypes.CTImageGif, ctypes.CTImageJpeg, ctypes.CTImageJpg, ctypes.CTImagePng, ctypes.CTImageSvgXml,
	ctypes.CTImageTiff, ctypes.CTImageVndMsPhoto, ctypes.CTImageXEmf, ctypes.CTImageXWmf,
}

// Run applies sheet.delete. Refusals, all before anything is written:
// not_found for the sheet; operation_failed for the only sheet, the
// last visible one, a workbook with a VBA project (its document modules
// name sheets), a relationships part that cannot be read, a sheet that
// owns a part outside ownedKinds, a chart or chartEx elsewhere or a
// pivot cache that reads it, another table's column formula that reads
// it, a reference DropSheet refuses, and DeleteGuard's constructs;
// unreadable_target for a table of the sheet that cannot be read, and
// for another worksheet or table that cannot be scanned and may name the
// sheet (its references could not be adjusted; a worksheet whose text
// names nothing the delete reaches is left alone, Workspace.LeavesAlone). Then every other worksheet's cell formulas and
// conditionalFormatting and dataValidations formulas are rewritten
// (DropInSheet, DropElement), the sheet goes (Workspace.DeleteSheet),
// the remaining defined names are rewritten, and each workbook view's
// active tab moves to a visible sheet (selected). The save asks for
// recalculation only when a formula read the sheet, and drops the
// calculation chain when the sheet held formulas (DropCalcChain). Deleted: the sheet and
// its own defined names; changed: each sheet and name rewritten; the
// ref-error hazard names every cell and name that became #REF!.
func (o *SheetDelete) Run(env *Env) error {
	ref, ok := env.WS.SheetRef(o.At.Name)
	if !ok {
		return Refuse(cli.CodeNotFound, "at", "sheet %s not found", o.At.Name)
	}
	sheets := env.WS.Sheets()
	if len(sheets) == 1 {
		return Refuse(cli.CodeOperationFailed, "at", "%s is the only sheet; a workbook keeps one", ref.Name)
	}
	visible := 0
	for _, s := range sheets {
		if s.Index != ref.Index && s.State == "visible" {
			visible++
		}
	}
	if visible == 0 {
		return Refuse(cli.CodeOperationFailed, "at", "%s is the last visible sheet; a workbook keeps one visible", ref.Name)
	}
	pkg := env.WS.Package()
	ct, err := pkg.ContentTypes()
	if err != nil {
		return err
	}
	owned, err := env.WS.OwnedParts(ref.Index)
	if err != nil {
		return err
	}
	ownedKey := map[string]bool{}
	tableParts := 0
	for _, part := range owned {
		typ, _ := ct.Lookup(part)
		if typ == ctypes.CTSpreadsheetmlTable {
			tableParts++
		}
		if !slices.Contains(ownedKinds, typ) {
			return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet delete refused",
				Detail: "the sheet holds a part of type " + typ + " (" + part + ")"}
		}
		ownedKey[opc.PartKey(part)] = true
	}
	var guard DeleteParts
	// The parts are found by the relationships that use them, in one
	// walk (RelTargets), not by a content-type lookup per part.
	targets, ok := env.WS.RelTargets(ctypes.RelVbaProject)
	if !ok {
		return unreadableRels()
	}
	if len(targets) > 0 {
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet delete refused",
			Detail: "the workbook has a VBA project, whose document modules name its sheets"}
	}
	for _, kind := range []struct {
		rel    string
		target *[]string
	}{{ctypes.RelChart, &guard.Charts}, {ctypes.RelChartEx, &guard.Charts}, {ctypes.RelPivotCacheDefinition, &guard.PivotCaches}} {
		found, ok := env.WS.RelTargets(kind.rel)
		if !ok {
			return unreadableRels()
		}
		for _, k := range slices.Sorted(maps.Keys(found)) {
			if kind.rel != ctypes.RelPivotCacheDefinition && ownedKey[k] {
				continue
			}
			text, err := env.WS.PartText(found[k])
			if err != nil {
				return err
			}
			*kind.target = append(*kind.target, text)
		}
	}
	if guard.Workbook, err = env.WS.PartText(env.WS.WorkbookPart()); err != nil {
		return err
	}
	var tables []string
	if ref.Kind == edit.KindWorksheet {
		refs, err := env.WS.Tables(ref.Name)
		if err != nil {
			return FromEdit(err, "at")
		}
		for _, t := range refs {
			tables = append(tables, t.Name)
		}
		if len(refs) < tableParts {
			// A table that cannot be read would go with the sheet while
			// references to its name stayed.
			return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: "a table on the sheet cannot be read",
				Detail: "the sheet has a table part whose name cannot be read, so references to it cannot be found"}
		}
	}
	order := env.WS.Order()

	// Rewrite every other worksheet; nothing is written before the
	// guards and every scan have passed (a later refusal rolls back the
	// plan's working copy anyway).
	type sheetDrop struct {
		ref     edit.SheetRef
		cells   Dropped
		elems   map[string]string
		changed int
	}
	var drops []sheetDrop
	depends := false
	for _, sr := range sheets {
		if sr.Index == ref.Index || sr.Kind != edit.KindWorksheet {
			continue
		}
		s, err := env.WS.Sheet(sr.Name)
		if err != nil {
			// A sheet that cannot be edited but names nothing the
			// delete reaches is left alone (§10); its tables are
			// still checked.
			if !env.WS.LeavesAlone(sr.Name, err, func(text string) bool {
				d, err := formula.DropSheet(text, order, ref.Name, tables)
				return err != nil || d.Text != text
			}) {
				return FromEdit(err, "at")
			}
			if err := tableFormulasGuard(env, sr.Name, order, ref.Name, tables); err != nil {
				return err
			}
			continue
		}
		ext, present, err := s.Element("extLst")
		if err != nil {
			return err
		}
		if present {
			guard.ExtLsts = append(guard.ExtLsts, [2]string{sr.Name, ext})
		}
		if err := tableFormulasGuard(env, sr.Name, order, ref.Name, tables); err != nil {
			return err
		}
		text, err := s.Text()
		if err != nil {
			return err
		}
		d, err := DropInSheet(text, order, ref.Name, tables)
		if err != nil {
			return err
		}
		sd := sheetDrop{ref: sr, cells: d, elems: map[string]string{}, changed: len(d.Rewrites)}
		depends = depends || d.Depends
		for _, local := range []string{"conditionalFormatting", "dataValidations"} {
			xml, present, err := s.Element(local)
			if err != nil {
				return err
			}
			if !present {
				continue
			}
			out, ed, err := DropElement(local, xml, order, ref.Name, tables)
			if err != nil {
				return err
			}
			depends = depends || ed.Depends
			for _, area := range ed.RefBlocks {
				env.RefErrors = append(env.RefErrors, formula.SheetPrefix(sr.Name, "")+area)
			}
			if ed.Count > 0 {
				sd.elems[local] = out
				sd.changed += ed.Count
			}
		}
		drops = append(drops, sd)
		env.WS.Release(sr.Name)
	}
	if err := DeleteGuard(guard, ref.Name, tables); err != nil {
		return err
	}
	names, err := env.WS.DefinedNames()
	if err != nil {
		return err
	}
	for _, n := range names {
		if _, err := formula.DropSheet(n.Text, order, ref.Name, tables); err != nil {
			return dropRefusal(err)
		}
	}
	hadFormulas, err := sheetHasFormulas(env, ref)
	if err != nil {
		return err
	}
	for _, sd := range drops {
		if sd.changed == 0 {
			continue
		}
		s, err := env.Sheet(sd.ref.Name, "at")
		if err != nil {
			return err
		}
		for _, f := range sd.cells.Rewrites {
			if err := s.SetFormulaText(f.Row, f.Col, f.Text); err != nil {
				return err
			}
		}
		for _, rc := range sd.cells.RefErrors {
			env.RefErrors = append(env.RefErrors, model.Cell(sd.ref.Name, rc[0], rc[1]))
		}
		for _, local := range []string{"conditionalFormatting", "dataValidations"} {
			if out, ok := sd.elems[local]; ok {
				if err := s.SetElement(local, out); err != nil {
					return err
				}
			}
		}
		env.ChangedSheet(sd.ref.Name, sd.changed)
	}

	before, err := env.WS.ActiveTabs()
	if err != nil {
		return err
	}
	del, err := env.WS.DeleteSheet(ref.Index)
	if err != nil {
		return FromEdit(err, "at")
	}
	env.Deleted = append(env.Deleted, model.SheetID(ref.Name))
	for _, n := range del.Names {
		env.Deleted = append(env.Deleted, model.NameID(ref.Name, n))
	}
	if names, err = env.WS.DefinedNames(); err != nil {
		return err
	}
	var texts []edit.NameText
	for i, n := range names {
		d, err := formula.DropSheet(n.Text, order, ref.Name, tables)
		if err != nil {
			return dropRefusal(err)
		}
		depends = depends || d.Depends
		if d.Text == n.Text {
			continue
		}
		texts = append(texts, edit.NameText{Index: i, Text: d.Text})
		id := model.NameID(n.Sheet, n.Name)
		env.ChangedName(id)
		if d.RefError {
			env.RefErrors = append(env.RefErrors, id)
		}
	}
	if err := env.WS.SetDefinedNameTexts(texts); err != nil {
		return err
	}
	if err := activateVisible(env, before, ref.Index); err != nil {
		return err
	}
	if depends {
		env.WS.MarkValues()
	}
	if hadFormulas {
		env.WS.DropCalcChain()
	}
	env.Removed = append(env.Removed, ref.Name)
	return nil
}

// unreadableRels is the refusal when a relationships part cannot be
// read: a part that reads the sheet (a chart, a pivot cache, a VBA
// project) could go unseen.
func unreadableRels() error {
	return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet delete refused",
		Detail: "a relationships part cannot be read, so what reads the sheet cannot all be found"}
}

// tableFormulasGuard refuses the delete when a table on sheet other has
// a calculated-column or totals-row formula that names the deleted sheet
// or one of its tables: table formulas are not rewritten.
func tableFormulasGuard(env *Env, other string, order []string, name string, tables []string) error {
	refs, err := env.WS.Tables(other)
	if err != nil {
		return FromEdit(err, "at")
	}
	for _, t := range refs {
		text, err := env.WS.PartText(t.Part)
		if err != nil {
			return err
		}
		err = sheet.FormulaTexts("table", text, func(_, _, _ int, f string) error {
			d, err := formula.DropSheet(f, order, name, tables)
			if err != nil || d.Text != f || d.Depends {
				return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet delete refused",
					Detail: "a column formula of table " + t.Name + " reads the sheet"}
			}
			return nil
		})
		if err != nil {
			var r *Rejection
			if errors.As(err, &r) {
				return r
			}
			return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: "a table cannot be read",
				Detail: "table " + t.Name + "'s column formulas cannot be read"}
		}
	}
	return nil
}

// sheetHasFormulas reports whether ref, a worksheet, holds a formula
// cell (its calculation chain entries go with it). Another kind of sheet
// holds none.
func sheetHasFormulas(env *Env, ref edit.SheetRef) (bool, error) {
	if ref.Kind != edit.KindWorksheet {
		return false, nil
	}
	s, err := env.Sheet(ref.Name, "at")
	if err != nil {
		return false, err
	}
	text, err := s.Text()
	if err != nil {
		return false, err
	}
	env.WS.Release(ref.Name)
	if !strings.Contains(text, "<f") && !strings.Contains(text, ":f") {
		return false, nil
	}
	found := false
	_, err = sheet.Scan(text, sheet.ScanOptions{
		From: 1, To: formula.MaxRows,
		Row: func(row *sheet.Row) error {
			for _, c := range row.Cells {
				if c.F.Present {
					found = true
					return sheet.ErrStopRows
				}
			}
			return nil
		},
	})
	return found, err
}

// activateVisible fixes the workbook views after deleting sheet
// deleted, before being each view's active tab before the delete: a
// view that was on the deleted sheet, or is now on a sheet that is not
// visible, moves to the nearest visible sheet and selects its tab (a
// sheet that cannot be edited is made active without selecting it).
func activateVisible(env *Env, before []int, deleted int) error {
	tabs, err := env.WS.ActiveTabs()
	if err != nil {
		return err
	}
	sheets := env.WS.Sheets()
	for view, tab := range tabs {
		if tab < 0 || tab >= len(sheets) {
			continue
		}
		wasOn := view < len(before) && before[view] == deleted
		if !wasOn && sheets[tab].State == "visible" {
			continue
		}
		next := tab
		if sheets[tab].State != "visible" {
			next = nearestVisible(sheets, tab)
		}
		if err := env.WS.SetActiveTab(view, next); err != nil {
			return err
		}
		if sheets[next].Kind == edit.KindWorksheet {
			// A sheet that cannot be edited becomes the active tab
			// without tabSelected: its defect does not block (§10).
			var u *edit.Unreadable
			if _, err := env.WS.Sheet(sheets[next].Name); errors.As(err, &u) {
				continue
			}
		}
		if err := selectTab(env, sheets[next], true); err != nil {
			return err
		}
	}
	return nil
}
