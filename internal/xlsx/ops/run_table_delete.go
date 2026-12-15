package ops

import (
	"errors"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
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

// TableDelete is table.delete.
type TableDelete struct {
	At TableAddress `json:"at" doc:"The table, by the name read shows: table:Sales."`
}

// opTableDelete is table.delete's entry in the operation table.
var opTableDelete = OpDef{
	Name: "table.delete", New: func() Spec { return &TableDelete{} },
	Summary: "Turns a table back into a plain range, as Excel's Convert to Range does: the table and its filter go; the cells keep their values, formulas and formats.",
	Rules:   tableDeleteRules,
	Refuses: []string{
		"a table a formula, a defined name, a conditional format, a data validation, another table's column formula or an extension list refers to (structured references such as Sales[Amount] are not rewritten)",
		"a table a pivot cache reads, and any table of a workbook with slicer or timeline caches",
		"a table whose filter has criteria (they hide rows)",
		"a table linked to a query (a table part with relationships of its own)",
	},
}

// Run removes the table: not_found at at when no worksheet has a table
// of that name (ignoring case); operation_failed at at for the
// constructs tableReaders refuses (detail the first: "formula
// Budget!B2", "name Total", ...), a filter with criteria (detail
// "auto_filter table Sales"), and a table part with relationships of
// its own (detail "query table"); unreadable_target at at for a
// worksheet whose formulas cannot be scanned and may name the table
// (Workspace.LeavesAlone: one that never names it is left alone). Then the table part and
// the sheet's relationship to it go (Sheet.DropRelPart), and its
// tablePart (TablePartsRemove; the tableParts element goes with its
// last, unless the sheet held it empty before the plan: then it is put
// back as it was, so an add and a delete write nothing). Deleted: the
// table.
func (o *TableDelete) Run(env *Env) error {
	book, err := surveyTables(env)
	if err != nil {
		return err
	}
	i := slices.IndexFunc(book.tables, func(t edit.TableRef) bool { return strings.EqualFold(t.Name, o.At.Name) })
	if i < 0 {
		return Refuse(cli.CodeNotFound, "at", "the workbook has no table %s", o.At.Name)
	}
	t := book.tables[i]
	refuse := func(msg, detail string) error {
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: msg, Detail: detail}
	}
	if own, err := env.WS.PartRels(t.Part); err != nil || own {
		return refuse("the table "+t.Name+" is linked to a query or another part; the tool does not delete it", "query table")
	}
	text, err := env.WS.PartText(t.Part)
	if err != nil {
		return err
	}
	if xml, ok := tableAutoFilterXML(text); ok {
		f, err := sheet.ReadAutoFilter(xml)
		if err != nil || f.Criteria() {
			return refuse("the table "+t.Name+"'s filter has criteria, which hide rows; a filter with criteria is not removed (clear its criteria in Excel first)", "auto_filter "+model.TableID(t.Name))
		}
	}
	if err := tableReaders(env, t, book); err != nil {
		return err
	}
	s, err := env.Sheet(t.Sheet, "at")
	if err != nil {
		return err
	}
	rels, err := s.RelParts(ctypes.RelTable)
	if err != nil {
		return FromEdit(err, "at")
	}
	for _, r := range rels {
		if opc.PartKey(r.Part) != opc.PartKey(t.Part) {
			continue
		}
		cur, present, err := s.Element("tableParts")
		if err != nil {
			return FromEdit(err, "at")
		}
		if present {
			out, found, err := TablePartsRemove(cur, r.RID)
			if err != nil {
				return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " cannot be edited safely", Detail: "its tableParts cannot be read: " + err.Error()}
			}
			if found && out == "" {
				out = emptyTableParts(s.BaseElement("tableParts"))
			}
			if found {
				if err := s.SetElement("tableParts", out); err != nil {
					return err
				}
			}
		}
		if err := s.DropRelPart(r.RID, r.Part); err != nil {
			return err
		}
	}
	env.Deleted = append(env.Deleted, model.TableID(t.Name))
	return nil
}

// tableAutoFilterXML returns the autoFilter child of the table part
// text (its bytes), when it has one.
func tableAutoFilterXML(text string) (string, bool) {
	depth := 0
	for i := 0; i < len(text); {
		tok, err := xmlscan.Next(text, i)
		if err != nil {
			return "", false
		}
		switch tok.Kind {
		case xmlscan.StartTag, xmlscan.EmptyTag:
			if depth == 1 && tok.Local(text) == "autoFilter" {
				end := tok.End
				if tok.Kind == xmlscan.StartTag {
					if _, end, err = xmlscan.ElementEnd(text, tok); err != nil {
						return "", false
					}
				}
				return text[tok.Start:end], true
			}
			if tok.Kind == xmlscan.StartTag {
				depth++
			}
		case xmlscan.EndTag:
			depth--
		}
		i = tok.End
	}
	return "", false
}

// tableReaders refuses deleting table t when anything refers to it
// (ReadsTable), checked in this order, the first found named in the
// detail: a defined name ("name Total"); on each worksheet in tab
// order, a cell formula in row-major order ("formula Budget!B2"; a
// structured reference without a table name counts inside the table),
// a conditional format or data validation formula ("conditional
// format on Budget", "data validation on Budget"), and an extension
// list formula ("extension list of Budget"); another table's column
// formula ("table Other"); a pivot cache whose source is the table; a
// workbook with slicer or timeline caches. A worksheet or table that
// cannot be scanned is unreadable_target at at, unless the worksheet's
// text never names the table (Workspace.LeavesAlone).
func tableReaders(env *Env, t edit.TableRef, book bookTables) error {
	name := t.Name
	refuse := func(what, detail string) error {
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: what + " refers to the table " + name + "; structured references are not rewritten, so the table is not deleted (change or remove the reference first)", Detail: detail}
	}
	unreadable := func(what string, err error) error {
		return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: what + " cannot be read, so references to the table " + name + " cannot all be found", Detail: err.Error()}
	}
	names, err := env.WS.DefinedNames()
	if err != nil {
		return FromEdit(err, "at")
	}
	for _, n := range names {
		if ReadsTable(n.Text, name, false) {
			return refuse("the defined name "+model.NameID(n.Sheet, n.Name), "name "+n.Name)
		}
	}
	r1, c1, r2, c2 := t.Ref.Bounds()
	own := sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}
	folded := casefold.Simple(name)
	for _, sr := range env.WS.Sheets() {
		if sr.Kind != edit.KindWorksheet || sr.Part == "" {
			continue
		}
		s, err := env.WS.Sheet(sr.Name)
		if err != nil {
			// A sheet that cannot be edited and never names the table
			// is left alone (§10); the table's own sheet is the target.
			if strings.EqualFold(sr.Name, t.Sheet) || !env.WS.LeavesAlone(sr.Name, err, func(text string) bool {
				return strings.Contains(casefold.Simple(text), folded)
			}) {
				return FromEdit(err, "at")
			}
			continue
		}
		home := strings.EqualFold(sr.Name, t.Sheet)
		text, err := s.Text()
		if err != nil {
			return err
		}
		if home || strings.Contains(casefold.Simple(text), folded) {
			hit := ""
			_, err = sheet.Scan(text, sheet.ScanOptions{From: 1, To: formula.MaxRows,
				Row: func(row *sheet.Row) error {
					for _, c := range row.Cells {
						inside := home && own.Meets(sheet.Box{R1: c.Row, C1: c.Col, R2: c.Row, C2: c.Col})
						if c.F.Present && c.F.Text != "" && ReadsTable(c.F.Text, name, inside) {
							hit = model.Cell(sr.Name, c.Row, c.Col)
							return sheet.ErrStopRows
						}
					}
					return nil
				}})
			if err != nil {
				return unreadable(model.SheetID(sr.Name), err)
			}
			if hit != "" {
				return refuse("the formula at "+hit, "formula "+hit)
			}
		}
		for _, k := range []struct{ local, what, detail string }{{"conditionalFormatting", "a conditional format on ", "conditional format "}, {"dataValidations", "a data validation on ", "data validation "}} {
			xml, present, err := s.Element(k.local)
			if err != nil {
				return FromEdit(err, "at")
			}
			if !present {
				continue
			}
			found := false
			if _, err := elementFormulaEdits(k.local, xml, func(f string) (string, error) {
				found = found || ReadsTable(f, name, false)
				return f, nil
			}); err != nil {
				return unreadable(k.what+model.SheetID(sr.Name), err)
			}
			if found {
				return refuse(k.what+model.SheetID(sr.Name), k.detail+model.SheetID(sr.Name))
			}
		}
		ext, present, err := s.Element("extLst")
		if err != nil {
			return FromEdit(err, "at")
		}
		if present && extFormulasRead(ext, name) {
			return refuse("the extension list of "+model.SheetID(sr.Name), "extension list of "+model.SheetID(sr.Name))
		}
		env.WS.Release(sr.Name)
	}
	for _, other := range book.tables {
		if other.Part == t.Part {
			continue
		}
		text, err := env.WS.PartText(other.Part)
		if err != nil {
			return err
		}
		err = sheet.FormulaTexts("table", text, func(_, _, _ int, f string) error {
			if ReadsTable(f, name, false) {
				return refuse("a column formula of the table "+other.Name, "table "+other.Name)
			}
			return nil
		})
		var r *Rejection
		if errors.As(err, &r) {
			return r
		}
		if err != nil {
			return unreadable("the table "+other.Name, err)
		}
	}
	caches, ok := env.WS.RelTargets(ctypes.RelPivotCacheDefinition)
	if !ok {
		return refuse("a part whose relationships cannot be read", "unreadable relationships")
	}
	for _, k := range slices.Sorted(maps.Keys(caches)) {
		src, err := env.WS.PartText(caches[k])
		if err != nil {
			return err
		}
		v := &pivotTableSource{tables: []string{name}}
		if err := tree.ScanString(src, v); err != nil {
			return unreadable("the pivot cache "+caches[k], err)
		}
		if v.found != "" {
			return refuse("the pivot cache "+caches[k], "pivot cache "+caches[k])
		}
	}
	wb, err := env.WS.PartText(env.WS.WorkbookPart())
	if err != nil {
		return err
	}
	if strings.Contains(wb, "slicerCache") || strings.Contains(wb, "timelineCache") {
		return refuse("the workbook's slicer or timeline caches, which can read tables,", "slicer or timeline caches")
	}
	return nil
}

// extFormulasRead reports whether a formula (an f element's text, such
// as an x14 conditional format's xm:f) in the extension list ext refers
// to table name.
func extFormulasRead(ext, name string) bool {
	if !strings.Contains(casefold.Simple(ext), casefold.Simple(name)) {
		return false
	}
	for i := 0; i < len(ext); {
		tok, err := xmlscan.Next(ext, i)
		if err != nil {
			return true // cannot tell: refuse
		}
		if tok.Kind == xmlscan.StartTag && tok.Local(ext) == "f" {
			contentEnd, end, err := xmlscan.ElementEnd(ext, tok)
			if err != nil {
				return true
			}
			if ReadsTable(xmlscan.DecodeText(ext[tok.End:contentEnd]), name, false) {
				return true
			}
			i = end
			continue
		}
		i = tok.End
	}
	return false
}
