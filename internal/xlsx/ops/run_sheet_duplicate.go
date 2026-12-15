package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// SheetDuplicate is sheet.duplicate.
type SheetDuplicate struct {
	At       SheetAddress  `json:"at" doc:"The worksheet to copy: sheet:Budget, or $name."`
	Name     string        `json:"name" doc:"The copy's name: 1 to 31 characters, none of : \\ / ? * [ ], not starting or ending with an apostrophe, not History."`
	As       *string       `json:"as" doc:"A name for the copy; later operations write $name for it."`
	To       *SheetAddress `json:"to" doc:"The sheet the copy goes next to, with position; left out, the copy goes right after at."`
	Position *Position     `json:"position" enum:"before,after" doc:"Before or after to; given with to only."`
}

// opSheetDuplicate is sheet.duplicate's entry in the operation table.
var opSheetDuplicate = OpDef{
	Name: "sheet.duplicate", New: func() Spec { return &SheetDuplicate{} },
	Summary: "Copies a worksheet: its cells, formats, merges, columns, rows, views, conditional formats, validations, filter, hyperlinks and print settings, and its sheet-scoped names (scoped to the copy, pointing at it). Formulas are copied as they are: one that names the source sheet still reads it. The copy goes right after the source, or before or after to.",
	Rules:   sheetDuplicateRules,
	Refuses: duplicateRefuses,
}

// Run applies sheet.duplicate. Refusals, all before anything is
// written: not_found for at or to; operation_failed at at for a sheet
// that is not a worksheet, a workbook with a VBA project (its document
// modules are bound to sheets by code name), a relationship the copy
// cannot keep (edit.CopyableRel: tables, drawings and charts, comments
// and VML, pivot tables, controls, anything else; detail names it),
// and a sheet-scoped name whose formula DuplicateNameText cannot
// rewrite; operation_failed at name for a name in use (ignoring case);
// unreadable_target at at for a sheet or relationships part that cannot
// be read, and for a sheet holding a conditional format, filter
// or sort whose dxfId names no dxfs entry (edit.Workspace.DanglingDxf;
// the copy would be a second dangling reference, the tool's own:
// ruling C13). Then the sheet's text as the plan leaves it is copied
// (DuplicateSheetXML) into a new part with its relationships
// (Workspace.CopySheet), its sheet-scoped names are copied scoped to the
// copy (CopyDefinedNames, DuplicateNameText), and the copy moves next to
// to, or right after at (MoveSheet; names by tab index follow). The save
// asks for recalculation when the copy lands inside a 3-D span, and
// drops the calculation chain when the copy holds formulas (their cells
// are not in it). Created: "sheet:Name". Changed: the copy and each
// copied name. Copied: the copy's part and the source's, so that the
// gate lets the copy hold the defects its source had in the input
// (an empty tableParts, a style index out of range: contract §10),
// reported as hazards, and refuses anything more.
func (o *SheetDuplicate) Run(env *Env) error {
	ref, ok := env.WS.SheetRef(o.At.Name)
	if !ok {
		return Refuse(cli.CodeNotFound, "at", "sheet %s not found", o.At.Name)
	}
	if ref.Kind != edit.KindWorksheet && ref.Kind != edit.KindMissing {
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet duplicate refused",
			Detail: "only a worksheet is copied; " + ref.Name + " is a chartsheet, dialog sheet or macro sheet"}
	}
	if _, exists := env.WS.SheetRef(o.Name); exists {
		return Refuse(cli.CodeOperationFailed, "name", "sheet %q already exists", o.Name)
	}
	to, after := ref, true
	if o.To != nil {
		if to, ok = env.WS.SheetRef(o.To.Name); !ok {
			return Refuse(cli.CodeNotFound, "to", "sheet %s not found", o.To.Name)
		}
		after = o.Position != nil && *o.Position == After
	}
	vba, ok := env.WS.RelTargets(ctypes.RelVbaProject)
	if !ok {
		return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: "a relationships part cannot be read",
			Detail: "a relationships part cannot be read, so a VBA project could go unseen"}
	}
	if len(vba) > 0 {
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet duplicate refused",
			Detail: "the workbook has a VBA project, whose document modules are bound to sheets by code name"}
	}
	s, err := env.Sheet(ref.Name, "at")
	if err != nil {
		return err
	}
	if r, ok := env.WS.DanglingDxf(s); ok {
		return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(ref.Name) + " cannot be copied safely",
			Detail: danglingDxfDetail(ref.Name, r)}
	}
	rels, err := env.WS.SheetRels(ref)
	if err != nil {
		return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(ref.Name) + " cannot be edited safely",
			Detail: "its relationships part cannot be read: " + err.Error()}
	}
	for _, r := range rels {
		if !edit.CopyableRel(r) {
			return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet duplicate refused",
				Detail: "the sheet holds " + relConstruct(r.Type) + ", which sheet.duplicate does not copy"}
		}
	}
	names, err := env.WS.DefinedNames()
	if err != nil {
		return err
	}
	type nameCopy struct {
		i          int
		name, text string
	}
	var copies []nameCopy
	for i, n := range names {
		if n.LocalID != ref.Index {
			continue
		}
		text, ok := DuplicateNameText(n.Text, ref.Name, o.Name)
		if !ok {
			return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet duplicate refused",
				Detail: "the formula of the sheet's name " + n.Name + " names the sheet and cannot be rewritten for the copy"}
		}
		copies = append(copies, nameCopy{i, n.Name, text})
	}
	text, err := s.Text()
	if err != nil {
		return err
	}
	src := env.IDs
	if src == nil {
		src = ids.Default()
	}
	copied, err := DuplicateSheetXML(text, src.GUID)
	if err != nil {
		return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(ref.Name) + " cannot be edited safely",
			Detail: "its markup cannot be read: " + err.Error()}
	}
	hadFormulas, err := sheetHasFormulas(env, ref)
	if err != nil {
		return err
	}

	before := env.WS.Order()
	nref, err := env.WS.CopySheet(ref, o.Name, copied)
	if err != nil {
		return FromEdit(err, "at")
	}
	nc := make([]edit.NameCopy, len(copies))
	for k, c := range copies {
		nc[k] = edit.NameCopy{Index: c.i, Text: c.text}
	}
	if err := env.WS.CopyDefinedNames(nref.Name, nc); err != nil {
		return FromEdit(err, "at")
	}
	perm, err := env.WS.MoveSheet(nref.Index, to.Index, after)
	if err != nil {
		return FromEdit(err, "at")
	}
	if perm[nref.Index] != nref.Index {
		// The copy is not last: a 3-D span may now cover it.
		stale, err := spansMoved(env, before, env.WS.Order())
		if err != nil {
			return err
		}
		if stale {
			env.WS.MarkValues()
		}
	}
	if hadFormulas {
		env.WS.DropCalcChain()
	}
	env.Copied = [2]string{nref.Part, ref.Part}
	env.Created = model.SheetID(nref.Name)
	env.ChangedSheet(nref.Name, 0)
	for _, c := range copies {
		env.ChangedName(model.NameID(nref.Name, c.name))
	}
	return nil
}

// danglingDxfDetail is the detail of sheet.duplicate's refusal of sheet
// name, which holds r, a reference naming no dxfs entry: the
// conditional format by its range ("Budget!G1:G5"), anything else by
// what it is.
func danglingDxfDetail(name string, r edit.DxfRef) string {
	what := "the sheet's " + strings.TrimPrefix(r.What(), "a ")
	if r.Element == "cfRule" {
		what = "the conditional format on " + formula.QuoteSheet(name) + "!" + r.Sqref
	}
	return what + " names dxfs entry " + r.Value + ", which does not exist; a copy would name it again"
}

// relConstruct names what a worksheet relationship of type typ holds,
// for a refusal's detail: the construct for the types the corpus
// sheets hold, else the type itself.
func relConstruct(typ string) string {
	for _, k := range []struct{ rel, what string }{
		{ctypes.RelTable, "a table"},
		{ctypes.RelDrawing, "a drawing (shapes, pictures or charts)"},
		{ctypes.RelComments, "comments"},
		{ctypes.RelVmlDrawing, "a legacy VML drawing (notes, form controls or header pictures)"},
		{ctypes.RelPivotTable, "a pivot table"},
		{ctypes.RelCtrlProp, "a form control"},
		{ctypes.RelControl, "an ActiveX control"},
		{ctypes.RelImage, "a background picture"},
		{ctypes.RelOleObject, "an OLE object"},
		{ctypes.RelPackage, "an embedded package"},
		{ctypes.RelCustomProperty, "a custom property"},
		{ctypes.RelHyperlink, "a hyperlink to a part of the package"},
		{ctypes.RelPrinterSettings, "an external printer settings link"},
	} {
		if ctypes.Is(typ, k.rel) {
			return k.what
		}
	}
	return "a part of relationship type " + typ
}
