package ops

import (
	"errors"
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/shift"
)

// The sheet delete kernel: pure.

// Dropped is what deleting a sheet does to the formulas of one other
// worksheet, or of a worksheet element.
type Dropped struct {
	// Rewrites are the cell formulas whose text changes (DropInSheet).
	Rewrites []FormulaRename
	// RefErrors are the cells (row, col) where a reference became #REF!.
	RefErrors [][2]int
	// Count is the number of texts rewritten (DropElement).
	Count int
	// RefBlocks are the first areas (A1, no sheet) of the conditional
	// formats and validations whose formula gained #REF! (DropElement).
	RefBlocks []string
	// RefError says some reference became #REF!; Depends that some
	// formula read the deleted sheet (formula.Drop).
	RefError, Depends bool
}

// DropInSheet returns the formula rewrites a worksheet (src its whole
// text) needs when sheet name, with tables, is deleted from a workbook
// whose tabs are tabs (formula.DropSheet on every <f> text). A
// formula.Refusal becomes a Rejection (dropRefusal).
func DropInSheet(src string, tabs formula.Tabs, name string, tables []string) (Dropped, error) {
	var out Dropped
	if !strings.Contains(src, "!") && !mentionsTable(src, tables) {
		return out, nil
	}
	_, err := sheet.Scan(src, sheet.ScanOptions{
		From: 1, To: formula.MaxRows,
		Row: func(row *sheet.Row) error {
			for _, cell := range row.Cells {
				if !cell.F.Present || cell.F.Text == "" {
					continue
				}
				d, err := formula.DropSheet(cell.F.Text, tabs, name, tables)
				if err != nil {
					return dropRefusal(err)
				}
				out.Depends = out.Depends || d.Depends
				if d.RefError {
					out.RefError = true
					out.RefErrors = append(out.RefErrors, [2]int{cell.Row, cell.Col})
				}
				if d.Text != cell.F.Text {
					out.Rewrites = append(out.Rewrites, FormulaRename{Row: cell.Row, Col: cell.Col, Text: d.Text})
				}
			}
			return nil
		},
	})
	if err != nil {
		return Dropped{}, err
	}
	return out, nil
}

// DropElement rewrites the formula texts of a worksheet's
// conditionalFormatting or dataValidations elements (xml as
// Sheet.Element returns it: one element or a run of siblings) for deleting sheet
// name with tables (formula.DropSheet, through shift.RewriteFormulas);
// any other element is returned as it is. Count is the number of texts
// changed; RefBlocks the first area of each block (a conditional format,
// a validation) whose formula gained #REF!.
func DropElement(local, xml string, tabs formula.Tabs, name string, tables []string) (string, Dropped, error) {
	var out Dropped
	if local != "conditionalFormatting" && local != "dataValidations" {
		return xml, out, nil
	}
	res, stats, err := shift.RewriteFormulas(local, xml, func(text string) (string, error) {
		d, err := formula.DropSheet(text, tabs, name, tables)
		if err != nil {
			return "", dropRefusal(err)
		}
		out.Depends = out.Depends || d.Depends
		out.RefError = out.RefError || d.RefError
		return d.Text, nil
	})
	if err != nil {
		return "", Dropped{}, err
	}
	out.Count = stats.Adjusted
	out.RefBlocks = stats.RefErrors
	return res, out, nil
}

// dropRefusal maps formula.DropSheet's *formula.Refusal onto an
// operation_failed Rejection naming the reference; any other error
// passes.
func dropRefusal(err error) error {
	var r *formula.Refusal
	if errors.As(err, &r) {
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet delete refused", Detail: "a reference (" + r.Reason + ")"}
	}
	return err
}

// mentionsTable reports whether src holds any of tables, ignoring case.
func mentionsTable(src string, tables []string) bool {
	if len(tables) == 0 {
		return false
	}
	folded := casefold.Simple(src)
	for _, t := range tables {
		if strings.Contains(folded, casefold.Simple(t)) {
			return true
		}
	}
	return false
}

// DeleteParts are the texts DeleteGuard reads (the glue fills them with
// Workspace.PartText): the chart parts the deleted sheet does not own,
// every pivot cache definition, the workbook part, and each other
// worksheet's extLst element (with the worksheet's name).
type DeleteParts struct {
	Charts, PivotCaches []string
	Workbook            string
	ExtLsts             [][2]string
}

// DeleteGuard refuses deleting sheet name, with tables, when a
// construct on deleteRefuses reads it and the delete cannot adjust it:
// a chart elsewhere or a pivot cache that names the sheet (RenameGuard's
// test); a pivot cache whose worksheetSource@name or rangeSet@name is one of the tables;
// slicer or timeline caches in a workbook whose deleted sheet has
// tables; and another worksheet's extLst (x14 conditional formats, data
// validations, sparklines) with a formula that may reference the sheet
// (ExtLstNamesSheet). Each is a Rejection,
// operation_failed, the construct in the detail.
func DeleteGuard(p DeleteParts, name string, tables []string) error {
	if err := RenameGuard(RenameParts{Charts: p.Charts, PivotCaches: p.PivotCaches}, name); err != nil {
		var r *Rejection
		if errors.As(err, &r) {
			return &Rejection{Code: r.Code, Field: "at", Msg: "sheet delete refused", Detail: r.Detail}
		}
		return err
	}
	refuse := func(detail string) error {
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "sheet delete refused", Detail: detail}
	}
	if len(tables) > 0 {
		for i, src := range p.PivotCaches {
			v := &pivotTableSource{tables: tables}
			if err := tree.ScanString(src, v); err != nil {
				return fmt.Errorf("scan pivot cache part %d: %w", i+1, err)
			}
			if v.found != "" {
				return refuse(fmt.Sprintf("pivot cache part %d reads table %q on the sheet", i+1, v.found))
			}
		}
		if strings.Contains(p.Workbook, "slicerCache") || strings.Contains(p.Workbook, "timelineCache") {
			return refuse("the workbook has slicer or timeline caches, which can read the sheet's tables")
		}
	}
	for _, e := range p.ExtLsts {
		if ExtLstNamesSheet(e[1], name) {
			return refuse(fmt.Sprintf("the extension list of sheet %q can name sheet %q (x14 formats, validations or sparklines)", e[0], name))
		}
	}
	return nil
}

// pivotTableSource finds a pivotSource whose name is one of tables.
type pivotTableSource struct {
	tables []string
	found  string
	ns     tree.NSStack
}

// Start checks a pivotSource's name against the tables.
func (v *pivotTableSource) Start(n *tree.Node) error {
	v.ns.Push(n)
	if !pivotSource(&v.ns, n) || v.found != "" {
		return nil
	}
	if s, ok := n.Attr("name"); ok {
		for _, t := range v.tables {
			if strings.EqualFold(s, t) {
				v.found = t
			}
		}
	}
	return nil
}

// End drops the element's namespace scope.
func (v *pivotTableSource) End(*tree.Node) error {
	v.ns.Pop()
	return nil
}

// Leaf does nothing.
func (v *pivotTableSource) Leaf(*tree.Node) error { return nil }
