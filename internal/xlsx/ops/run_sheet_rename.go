package ops

import (
	"errors"
	"fmt"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// SheetRename is sheet.rename.
type SheetRename struct {
	At   SheetAddress `json:"at" doc:"The sheet: sheet:Budget, or $name."`
	Name string       `json:"name" doc:"The new name (rules as for sheet.add)."`
}

// opSheetRename is sheet.rename's entry in the operation table.
var opSheetRename = OpDef{
	Name: "sheet.rename", New: func() Spec { return &SheetRename{} },
	Summary: "Renames a sheet and every reference to it: formulas on every sheet, defined names, and the other references help lists.",
	Rules:   sheetRenameRules,
	Adjusts: renameAdjusts, Refuses: renameRefuses,
}

// Run (chunk G12): not_found for the sheet; a name taken by another
// sheet (ignoring case) is operation_failed (path name); the same name
// is a no-op. First RenameGuard (renameguard.go, K15) over the chart,
// chartEx, pivot-cache, external-link, drawing, form control and VML
// parts (renameGuardParts), refusing with operation_failed and the
// construct as detail; the drawings' internal hyperlinks are renamed in
// memory (RenameDrawingLinks, ruling C8), one that names the sheet and
// does not lex refusing, and written after the rename (setDrawingLinks:
// opc.Rels.SetTarget, the relationships part declared); and every
// table part's column formulas are rewritten in memory (RenameTable),
// a table that cannot be read refusing with unreadable_target. Then it
// renames (WS.RenameSheet), rewrites every cell formula that names the
// sheet (RenameInSheet per worksheet, written with Sheet.SetFormulaText,
// Released when unchanged), defined names (RenameText,
// SetDefinedNameTexts), each sheet's conditionalFormatting,
// dataValidations and hyperlinks (RenameElement, renameelement.go, K16)
// and extLst (RenameExtLst: x14 formats, validations, sparklines;
// Element/SetElement), and the changed table parts (SetPartText). It
// records env.Renamed = [old, new] so apply rebases earlier units and
// aliases. When an earlier operation of the plan renamed the sheet, a
// rewritten text that differs from the input's only in how sheet
// prefixes are spelt is written as the input held it
// (renamerestore.go: rulings R2, R4). Changed: every sheet whose
// formulas or tables' formulas changed and the renamed sheet, each
// followed by the ranges of its hyperlinks whose location the rename
// rewrote (Env.ChangedLink; the sheet, for such a link whose ref does
// not parse), then its tables (read shows them under its new name), then
// the names scoped to it (their addresses carry its name) and the names
// whose text names it, in read's order. Another worksheet that cannot
// be edited is left alone when its text names nothing the rename changes
// (Workspace.LeavesAlone); otherwise it is unreadable_target at at,
// naming the renamed sheet by its old name.
func (o *SheetRename) Run(env *Env) error {
	ref, ok := env.WS.SheetRef(o.At.Name)
	if !ok {
		return Refuse(cli.CodeNotFound, "at", "sheet %s not found", o.At.Name)
	}
	if ref.Name == o.Name {
		return nil
	}
	if other, exists := env.WS.SheetRef(o.Name); exists && other.Index != ref.Index {
		return Refuse(cli.CodeOperationFailed, "name", "sheet %s already exists", o.Name)
	}

	parts, links, err := renameGuardParts(env)
	if err != nil {
		return err
	}
	if err := RenameGuard(parts, ref.Name); err != nil {
		return err
	}
	links, err = RenameDrawingLinks(links, ref.Name, o.Name)
	if err != nil {
		return err
	}
	keep, err := newRenameRestore(env, ref, o.Name)
	if err != nil {
		return err
	}
	tables, own, err := renameTables(env, ref.Name, o.Name, keep)
	if err != nil {
		return err
	}
	if err := env.WS.RenameSheet(ref.Name, o.Name); err != nil {
		return FromEdit(err, "at")
	}
	if err := setDrawingLinks(env, links); err != nil {
		return err
	}
	for _, sr := range env.WS.Sheets() {
		if sr.Kind != edit.KindWorksheet {
			continue
		}
		s, err := env.WS.Sheet(sr.Name)
		if err != nil {
			// Another sheet that cannot be edited but names nothing
			// the rename reaches is left alone (§10).
			if sr.Index == ref.Index || !env.WS.LeavesAlone(sr.Name, err, func(text string) bool {
				return formula.Rename(text, ref.Name, o.Name) != text
			}) {
				// The renamed sheet is opened by its new name; the
				// refusal names it as the plan did.
				var u *edit.Unreadable
				if sr.Index == ref.Index && errors.As(err, &u) {
					err = &edit.Unreadable{Target: model.SheetID(ref.Name), Detail: u.Detail}
				}
				return FromEdit(err, "at")
			}
			continue
		}
		text, err := s.Text()
		if err != nil {
			return err
		}
		shown := sr.Name // the sheet's name in the input
		if sr.Index == ref.Index {
			shown = ref.Name
		}
		rewrites, err := RenameInSheet(text, ref.Name, o.Name)
		if err != nil {
			return invalidFormula(err, ref.Name, "the cell formula at %s", shown)
		}
		if err := keep.cells(s, rewrites); err != nil {
			return err
		}
		adjusted := len(rewrites)
		var links linkRenames
		ext, present, err := s.Element("extLst")
		if err != nil {
			return err
		}
		if present {
			out, count, err := RenameExtLst(ext, ref.Name, o.Name)
			if err != nil {
				return invalidFormula(err, ref.Name, "a formula in the extension list of sheet %s", shown)
			}
			if count > 0 {
				if err := s.SetElement("extLst", keep.element(s, "extLst", out, "", "")); err != nil {
					return err
				}
				adjusted += count
			}
		}
		for _, t := range tables[sr.Index] {
			if err := env.WS.SetPartText(t.part, t.text); err != nil {
				return err
			}
			adjusted += t.count
		}
		for _, local := range []string{"conditionalFormatting", "dataValidations", "hyperlinks"} {
			xml, present, err := s.Element(local)
			if err != nil {
				return err
			}
			if !present {
				continue
			}
			// Element can return several sibling elements; the kernel scans
			// one XML document, so supply a temporary enclosing root
			// with the worksheet's namespace declarations (an element
			// uses the root's prefixes: x:, r:id, xr:uid).
			const root = "renameRoot"
			open := "<" + root + s.RootDeclarations() + ">"
			out, count, err := RenameElement(local, open+xml+"</"+root+">", ref.Name, o.Name)
			if err != nil {
				what := map[string]string{"conditionalFormatting": "a conditional formatting", "dataValidations": "a data validation", "hyperlinks": "a hyperlink"}[local]
				return invalidFormula(err, ref.Name, what+" formula on sheet %s", shown)
			}
			if count > 0 {
				if local == "hyperlinks" {
					links = renamedLinks(xml, s.RootDeclarations(), ref.Name, o.Name)
				} else {
					adjusted += count
				}
				out = out[len(open) : len(out)-len(root)-3]
				if err := s.SetElement(local, keep.element(s, local, out, open, "</"+root+">")); err != nil {
					return err
				}
			}
		}
		if adjusted > 0 || strings.EqualFold(sr.Name, o.Name) || links.unparsed {
			env.ChangedSheet(sr.Name, adjusted)
		}
		// A link whose location now names the new name reads
		// differently at its range (R1), listed as range.set_hyperlink
		// lists it.
		for _, a := range links.areas {
			r1, c1, r2, c2 := a.Bounds()
			env.ChangedLink(sr.Name, r1, c1, r2, c2)
		}
		env.WS.Release(sr.Name)
	}
	// The renamed sheet's tables read under its new name (R1), after
	// the sheets and before the names, as read lists them.
	for _, t := range own {
		env.ChangedTable(o.Name, t)
	}
	names, err := env.WS.DefinedNames()
	if err != nil {
		return err
	}
	var texts []edit.NameText
	for i, n := range names {
		text, ok := RenameChecked(n.Text, ref.Name, o.Name)
		if !ok {
			return invalidFormula(&InvalidFormula{}, ref.Name, "the defined name %s", n.Name)
		}
		// A name scoped to the sheet has a new address (ruling C14); a
		// name whose text names the sheet reads differently (R1). Each is
		// listed once, in the workbook's order (read's).
		scoped := n.Sheet != "" && strings.EqualFold(n.Sheet, o.Name)
		if text != n.Text {
			texts = append(texts, edit.NameText{Index: i, Text: text})
		}
		if scoped || (text != n.Text && n.LocalID >= -1) {
			env.ChangedName(model.NameID(n.Sheet, n.Name))
		}
	}
	if err := keep.names(texts); err != nil {
		return err
	}
	if err := env.WS.SetDefinedNameTexts(texts); err != nil {
		return err
	}
	if len(texts) > 0 {
		env.WS.MarkValues()
	}
	// A non-worksheet sheet can still be renamed.
	if ref.Kind != edit.KindWorksheet {
		env.ChangedSheet(o.Name, 0)
	}
	env.Renamed = append(env.Renamed, [2]string{ref.Name, o.Name})
	return nil
}

// renameGuardParts reads the parts RenameGuard checks: by content type
// the charts, chartExs, pivot caches, external links, drawings and VML
// parts, and by relationship the form controls (ctrlProp parts, which
// have no content type of their own in ctypes). It also returns the
// drawings' internal hyperlinks (hyperlink relationships, not
// external, whose target starts with "#") for RenameDrawingLinks, each
// marked Shadowed when an earlier relationship of its part has its id.
// A relationships part that cannot be read refuses: a form control or
// a drawing hyperlink that names the sheet could go unseen; so does a
// part whose bytes cannot be read (guardText).
func renameGuardParts(env *Env) (RenameParts, []DrawingLink, error) {
	var parts RenameParts
	var links []DrawingLink
	pkg := env.WS.Package()
	ct, err := pkg.ContentTypes()
	if err != nil {
		return parts, nil, err
	}
	unreadable := &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet rename refused",
		Detail: "a relationships part cannot be read, so what names the sheet cannot all be found"}
	for _, part := range pkg.Names() {
		typ, _ := ct.Lookup(part)
		var target *[]string
		switch typ {
		case ctypes.CTDrawingmlChart:
			target = &parts.Charts
		case ctypes.CTMsOfficeChartex:
			target = &parts.ChartExs
		case ctypes.CTSpreadsheetmlPivotCacheDefinition:
			target = &parts.PivotCaches
		case ctypes.CTSpreadsheetmlExternalLink:
			target = &parts.ExternalLinks
		case ctypes.CTDrawing:
			target = &parts.Drawings
			rels, err := pkg.Rels(part)
			if err != nil {
				return parts, nil, unreadable
			}
			seen := map[string]bool{}
			for _, r := range rels.All() {
				shadowed := seen[r.ID]
				seen[r.ID] = true
				if !ctypes.Is(r.Type, ctypes.RelHyperlink) || r.External() {
					continue
				}
				if loc, ok := strings.CutPrefix(r.Target, "#"); ok {
					links = append(links, DrawingLink{Drawing: part, ID: r.ID, Location: loc, Shadowed: shadowed})
				}
			}
		case ctypes.CTVmlDrawing:
			target = &parts.VMLs
		}
		if target != nil {
			text, err := guardText(env, part)
			if err != nil {
				return parts, nil, err
			}
			*target = append(*target, text)
		}
	}
	ctrl, ok := env.WS.RelTargets(ctypes.RelCtrlProp)
	if !ok {
		return parts, nil, unreadable
	}
	for _, k := range slices.Sorted(maps.Keys(ctrl)) {
		text, err := guardText(env, ctrl[k])
		if err != nil {
			return parts, nil, err
		}
		parts.CtrlProps = append(parts.CtrlProps, text)
	}
	return parts, links, nil
}

// setDrawingLinks writes the drawing hyperlinks RenameDrawingLinks
// rewrote: each one's target becomes "#" and its new location
// (opc.Rels.SetTarget, which changes only that attribute), its
// drawing's relationships part declared in the write set.
func setDrawingLinks(env *Env, links []DrawingLink) error {
	pkg := env.WS.Package()
	for _, l := range links {
		rels, err := pkg.Rels(l.Drawing)
		if err != nil {
			return err
		}
		env.WS.Core().DeclarePart(rels.Name())
		if err := rels.SetTarget(l.ID, "#"+l.Location); err != nil {
			return err
		}
	}
	return nil
}

// guardText is part's text for RenameGuard. A part whose bytes cannot be
// read (a corrupt zip member) refuses with operation_failed: whether it
// names the sheet is unknown.
func guardText(env *Env, part string) (string, error) {
	text, err := env.WS.PartText(part)
	if err != nil {
		return "", &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet rename refused",
			Detail: part + " cannot be read, so whether it names the sheet is unknown"}
	}
	return text, nil
}

// tableRename is one table part's new text for a sheet rename and the
// number of its formulas that changed.
type tableRename struct {
	part, text string
	count      int
}

// renameTables returns, by worksheet index (stable across the rename,
// which changes the sheet's name), the table parts whose
// calculated-column or totals-row formulas name sheet old (RenameTable
// with name), nothing written yet, and the names of the tables on sheet
// old itself, in its order (read's): each is shown under the new name.
// A worksheet whose tables cannot be listed, or a table part that cannot
// be scanned, refuses with unreadable_target: its formulas could keep the
// old name. A part keep finds differs from its input only in spelling
// gets its input text.
func renameTables(env *Env, old, name string, keep *renameRestore) (map[int][]tableRename, []string, error) {
	out := map[int][]tableRename{}
	var own []string
	for _, sr := range env.WS.Sheets() {
		if sr.Kind != edit.KindWorksheet {
			continue
		}
		refs, err := env.WS.Tables(sr.Name)
		if err != nil {
			return nil, nil, &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: "a table cannot be read",
				Detail: "the tables of sheet " + sr.Name + " cannot be read, so their formulas cannot be renamed"}
		}
		for _, t := range refs {
			if sr.Name == old {
				own = append(own, t.Name)
			}
			text, err := env.WS.PartText(t.Part)
			if err != nil {
				return nil, nil, err
			}
			changed, count, err := RenameTable(text, old, name)
			var bad *InvalidFormula
			if errors.As(err, &bad) {
				return nil, nil, invalidFormula(err, old, "a column formula of table %s", t.Name)
			}
			if err != nil {
				return nil, nil, &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: "a table cannot be read",
					Detail: "table " + t.Name + "'s column formulas cannot be read"}
			}
			if count > 0 {
				if changed, err = keep.table(t.Part, changed); err != nil {
					return nil, nil, err
				}
				out[sr.Index] = append(out[sr.Index], tableRename{part: t.Part, text: changed, count: count})
			}
		}
	}
	return out, own, nil
}

// invalidFormula turns a kernel's *InvalidFormula into the refusal help
// lists ("a formula naming the sheet that does not lex cleanly"):
// operation_failed at at, the detail naming where (format with what,
// then the cell the kernel knows, qualified by the sheet). Any other
// error is returned as it is.
func invalidFormula(err error, old, format, what string) error {
	var bad *InvalidFormula
	if !errors.As(err, &bad) {
		return err
	}
	where := fmt.Sprintf(format, what)
	if bad.At != "" {
		where = fmt.Sprintf(format, formula.SheetPrefix(what, "")+bad.At)
	}
	return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet rename refused",
		Detail: fmt.Sprintf("%s does not lex cleanly and names sheet %q, so it cannot be renamed", where, old)}
}
