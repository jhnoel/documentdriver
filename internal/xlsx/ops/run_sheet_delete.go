package ops

import (
	"bytes"
	"errors"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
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
	Summary: "Deletes a sheet with its drawings, charts, comments and tables; references to it on other sheets and in defined names become #REF!, and its own defined names go; hyperlinks, drawing text links and form control links to it are left and reported as dangling-link hazards.",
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
// ref-error hazard names every cell and name that became #REF!. What it
// leaves naming the sheet (hyperlinks, drawing text links, form control
// links) apply reports as dangling-link hazards at the end of the plan
// (DanglingLinks), where a later op may have made the sheet again.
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
	tabs := formula.Tabs{Order: env.WS.Order(), NoCells: make([]bool, len(sheets))}
	for i, s := range sheets {
		tabs.NoCells[i] = s.Kind == edit.KindChartsheet
	}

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
				d, err := formula.DropSheet(text, tabs, ref.Name, tables)
				return err != nil || d.Text != text
			}) {
				return FromEdit(err, "at")
			}
			if err := tableFormulasGuard(env, sr.Name, tabs, ref.Name, tables); err != nil {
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
		if err := tableFormulasGuard(env, sr.Name, tabs, ref.Name, tables); err != nil {
			return err
		}
		text, err := s.Text()
		if err != nil {
			return err
		}
		d, err := DropInSheet(text, tabs, ref.Name, tables)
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
			out, ed, err := DropElement(local, xml, tabs, ref.Name, tables)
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
		if _, err := formula.DropSheet(n.Text, tabs, ref.Name, tables); err != nil {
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
		d, err := formula.DropSheet(n.Text, tabs, ref.Name, tables)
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
func tableFormulasGuard(env *Env, other string, tabs formula.Tabs, name string, tables []string) error {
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
			d, err := formula.DropSheet(f, tabs, name, tables)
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

// DanglingLink is a reference to a deleted sheet that sheet.delete
// leaves as it was (contract §3), as the dangling-link hazard reports
// it (ruling C10): ID the hyperlink's cell or area, or the sheet
// holding the drawing or form control; Detail the location or formula.
type DanglingLink struct {
	ID, Detail string
}

// DanglingLinks returns the references of ws, as the plan leaves it,
// that name a sheet in gone (sheets the plan deleted that no sheet of
// ws is called), in tab order: on each worksheet, its cell hyperlinks
// whose location (an internal link: no relationship) names one, id the
// hyperlink's ref on that sheet; on every sheet, its drawings' internal
// hyperlink locations and shape text links (sp@textlink) and its form
// controls' formulas (ctrlProp formControlPr's fmlaLink, fmlaRange,
// fmlaGroup and fmlaTxbx; a legacy VML control's x:Fmla* elements), id
// the sheet. Text inside strings (INDIRECT("Gone!A1")) is not parsed.
// A sheet or part that cannot be read is passed over: a defect of the
// input never blocks (contract §10), and what it names is unknown.
func DanglingLinks(ws *edit.Workspace, gone []string) []DanglingLink {
	names := func(f string) bool {
		return slices.ContainsFunc(gone, func(g string) bool { return namesSheet(f, g) })
	}
	touched := ws.Touched()
	var out []DanglingLink
	for _, sr := range ws.Sheets() {
		if sr.Part == "" {
			continue
		}
		if sr.Kind == edit.KindWorksheet && mayHoldLinks(ws, sr, touched) {
			out = append(out, cellLinks(ws, sr, names)...)
		}
		out = append(out, partLinks(ws, sr, names)...)
	}
	return out
}

// mayHoldLinks reports whether worksheet sr may hold cell hyperlinks,
// so that cellLinks opens it: true when the plan touched its part
// (touched is ws.Touched) or its part cannot be read here, and
// otherwise when its text has "hyperlink" in it or is UTF-16. The test is a
// prefilter on the text, not a parse: it spares a full scan of every
// large untouched sheet with no hyperlinks (a sheet.delete of a small
// sheet beside a 200,000-row one took twice the time and 30 MB more
// without it). The part is streamed (opc.Part.WriteTo), never held
// whole, and the stream stops at the first match.
func mayHoldLinks(ws *edit.Workspace, sr edit.SheetRef, touched []string) bool {
	if slices.Contains(touched, opc.PartKey(sr.Part)) {
		return true
	}
	pt, err := ws.Package().Part(sr.Part)
	if err != nil {
		return true
	}
	w := &containsWriter{needle: []byte("hyperlink")}
	if _, err := pt.WriteTo(w); err != nil {
		return true // found (errFound), or unreadable: cellLinks decides
	}
	return false
}

// cellLinks returns the internal cell hyperlinks of worksheet sr (as
// the overlay leaves them) whose location names reports true for; none
// when the sheet or its hyperlinks cannot be read.
func cellLinks(ws *edit.Workspace, sr edit.SheetRef, names func(string) bool) []DanglingLink {
	s, err := ws.Sheet(sr.Name)
	if err != nil {
		return nil
	}
	defer ws.Release(sr.Name)
	xml, present, err := s.Element("hyperlinks")
	if err != nil || !present {
		return nil
	}
	list, err := sheet.ReadHyperlinks(xml, s.RootDeclarations())
	if err != nil {
		return nil
	}
	var out []DanglingLink
	for _, h := range list.Links {
		if h.RID != "" || h.Location == "" || !names(h.Location) {
			continue // an external link's location is a place in its target
		}
		id := model.SheetID(sr.Name)
		if h.AreaOK {
			id = model.Qualified(sr.Name, h.Area)
		}
		out = append(out, DanglingLink{ID: id, Detail: h.Location})
	}
	return out
}

// partLinks returns the references sr's drawings and form controls
// hold (DanglingLinks) that names reports true for, id the sheet, in
// the order of sr's relationships; a part or relationships part that
// cannot be read gives none.
func partLinks(ws *edit.Workspace, sr edit.SheetRef, names func(string) bool) []DanglingLink {
	rels, err := ws.Package().Rels(sr.Part)
	if err != nil {
		return nil
	}
	id := model.SheetID(sr.Name)
	var out []DanglingLink
	add := func(fs []string) {
		for _, f := range fs {
			if names(f) {
				out = append(out, DanglingLink{ID: id, Detail: f})
			}
		}
	}
	for _, r := range rels.All() {
		if r.External() {
			continue
		}
		target, err := rels.TargetPart(r)
		if err != nil {
			continue
		}
		switch {
		case ctypes.Is(r.Type, ctypes.RelDrawing):
			add(drawingLinks(ws, target))
			if text, err := ws.PartText(target); err == nil {
				add(linkFormulas(text, false))
			}
		case ctypes.Is(r.Type, ctypes.RelCtrlProp):
			if text, err := ws.PartText(target); err == nil {
				add(linkFormulas(text, true))
			}
		case ctypes.Is(r.Type, ctypes.RelVmlDrawing):
			if text, err := ws.PartText(target); err == nil {
				add(vmlFormulas(text))
			}
		}
	}
	return out
}

// drawingLinks returns the locations of drawing part's internal
// hyperlinks (relationship targets "#Sheet!A1"); none when its
// relationships cannot be read.
func drawingLinks(ws *edit.Workspace, part string) []string {
	rels, err := ws.Package().Rels(part)
	if err != nil {
		return nil
	}
	var out []string
	for _, r := range rels.All() {
		if loc, ok := strings.CutPrefix(r.Target, "#"); ok && !r.External() && ctypes.Is(r.Type, ctypes.RelHyperlink) {
			out = append(out, loc)
		}
	}
	return out
}

// linkFormulas returns the formulas a drawing part's shapes link their
// text to (sp@textlink; control false) or a form control part's
// formControlPr formula attributes (formControlAttrs; control true), in
// document order; none when src does not scan.
func linkFormulas(src string, control bool) []string {
	v := &linkFormulaVisitor{control: control}
	if err := tree.ScanString(src, v); err != nil {
		return nil
	}
	return v.found
}

// linkFormulaVisitor collects linkFormulas' attribute values.
type linkFormulaVisitor struct {
	control bool
	found   []string
}

// Start collects the formula attributes of an sp (a drawing) or a
// formControlPr (a form control).
func (v *linkFormulaVisitor) Start(n *tree.Node) error {
	switch {
	case !v.control && n.Local() == "sp":
		if f, ok := n.Attr("textlink"); ok && f != "" {
			v.found = append(v.found, f)
		}
	case v.control && n.Local() == "formControlPr":
		for _, a := range formControlAttrs {
			if f, ok := n.Attr(a); ok && f != "" {
				v.found = append(v.found, f)
			}
		}
	}
	return nil
}

// End does nothing: the formulas are attributes.
func (v *linkFormulaVisitor) End(*tree.Node) error { return nil }

// Leaf does nothing: the formulas are attributes.
func (v *linkFormulaVisitor) Leaf(*tree.Node) error { return nil }

// vmlFormulas returns the texts of a VML part's x:Fmla* elements (a
// legacy form control's formulas), decoded, in document order; none
// when src does not lex. VML as Excel writes it is not well-formed XML,
// so it is walked as xmlscan tokens (as vmlNamesSheet does).
func vmlFormulas(src string) []string {
	var out []string
	inFmla := false
	for pos := 0; pos < len(src); {
		t, err := xmlscan.Next(src, pos)
		if err != nil {
			return nil
		}
		pos = t.End
		if t.Kind == xmlscan.Text && inFmla {
			out = append(out, xmlscan.DecodeText(src[t.Start:t.End]))
		}
		inFmla = t.Kind == xmlscan.StartTag && strings.HasPrefix(t.Local(src), "Fmla")
	}
	return out
}

// errFound stops containsWriter's stream at its first match.
var errFound = errors.New("found")

// containsWriter is an io.Writer that looks for needle in the bytes
// streamed through it, across write boundaries, and fails with
// errFound once it has seen it, or at once when the stream starts as
// UTF-16, in which it cannot see it.
type containsWriter struct {
	needle []byte
	tail   []byte // the last len(needle)-1 bytes written
	begun  bool   // something was written
}

// Write looks for the needle in p and where it straddles the previous
// write; it reports errFound on a match.
func (c *containsWriter) Write(p []byte) (int, error) {
	if !c.begun && len(p) > 0 && (p[0] == 0xFF || p[0] == 0xFE) {
		return 0, errFound
	}
	c.begun = true
	k := len(c.needle) - 1
	edge := append(c.tail, p[:min(k, len(p))]...)
	if bytes.Contains(edge, c.needle) || bytes.Contains(p, c.needle) {
		return 0, errFound
	}
	if len(edge) > k {
		edge = edge[len(edge)-k:]
	}
	c.tail = append(c.tail[:0], edge...)
	if len(p) >= k {
		c.tail = append(c.tail[:0], p[len(p)-k:]...)
	}
	return len(p), nil
}
