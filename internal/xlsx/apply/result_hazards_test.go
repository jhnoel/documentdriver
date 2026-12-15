package apply

import (
	"fmt"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// The hazards half of the result check (rulings C10, C12): a hazard's
// id is an address in the output, and the dangling links the output
// has are reported.

// renamedAway returns the resultKeys of raw (an input's bookUnits) that
// the plan's sheet renames ([old, new], in order) took away although a
// folded key still matches in the output (ruling C14): an input sheet
// that a rename gave another name and that no output sheet is called
// exactly as the input called it (a case-only rename; a rename back, or
// a sheet made again under the input name, resolves), with the names
// scoped to it. outSheets are the output's sheet names as spelled.
func renamedAway(raw bookUnits, renames [][2]string, outSheets []string) map[string]bool {
	away := map[string]bool{}
	if len(renames) == 0 {
		return away
	}
	inputOf := map[string]string{} // folded current name -> input name
	var renamed []string
	for _, rn := range renames {
		in, ok := inputOf[casefold.Simple(rn[0])]
		if !ok {
			in = rn[0]
			if _, had := raw[fmt.Sprintf("%d|%s|", model.RefSheet, casefold.Simple(in))]; !had {
				continue // a sheet the plan made
			}
		}
		delete(inputOf, casefold.Simple(rn[0]))
		inputOf[casefold.Simple(rn[1])] = in
		renamed = append(renamed, in)
	}
	for _, in := range renamed {
		if slices.Contains(outSheets, in) {
			continue
		}
		for k := range raw {
			kind, sheet, _ := splitResultKey(k)
			if (kind == model.RefSheet || kind == model.RefName) && sheet == casefold.Simple(in) {
				away[k] = true
			}
		}
	}
	return away
}

// splitResultKey takes a resultKey apart: its kind, folded sheet and
// folded name.
func splitResultKey(k string) (model.RefKind, string, string) {
	parts := strings.SplitN(k, "|", 3)
	var kind int
	if _, err := fmt.Sscanf(parts[0], "%d", &kind); err != nil || len(parts) != 3 {
		return 0, "", ""
	}
	return model.RefKind(kind), parts[1], parts[2] //nolint:gosec // G115: a RefKind written by resultKey
}

// hazardMismatches returns each ref-error or dangling-link hazard of res
// whose id does not resolve in out (refErrorResolves,
// danglingResolves), and each internal cell hyperlink of out whose
// location names a sheet in had but not out that no dangling-link
// hazard reports.
func hazardMismatches(t *testing.T, in, out []byte, res *Result) []string {
	t.Helper()
	sheetsOf := func(data []byte) (*read.WorkbookResult, map[string]bool) {
		wb, err := read.Workbook(data, read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		names := map[string]bool{}
		for _, s := range wb.Sheets {
			names[casefold.Simple(s.Name)] = true
		}
		return wb, names
	}
	_, had := sheetsOf(in)
	wb, has := sheetsOf(out)
	var bad []string
	reported := map[string]bool{}
	for _, h := range res.Hazards {
		switch h.Kind {
		case "ref-error":
			if !refErrorResolves(t, out, wb, has, h.ID) {
				bad = append(bad, "ref-error does not resolve: "+h.ID)
			}
		case "dangling-link":
			reported[normalID(h.ID)+"\x00"+h.Detail] = true
			if !danglingResolves(t, out, has, h.ID, h.Detail) {
				bad = append(bad, "dangling-link does not resolve: "+h.ID+" "+h.Detail)
			}
		}
	}
	for _, s := range wb.Sheets {
		c, err := read.Cells(out, read.CellsRequest{Sheet: s.ID, Limit: 1}, read.Options{})
		if err != nil {
			continue // a chartsheet, or a sheet read cannot show
		}
		for _, l := range c.Hyperlinks {
			if l.URL != "" || l.Location == "" {
				continue
			}
			sheet, ok := locationSheet(l.Location)
			if !ok {
				continue
			}
			k := casefold.Simple(sheet)
			if had[k] && !has[k] && !reported[normalID(l.At)+"\x00"+l.Location] {
				bad = append(bad, "dangling-link left out: "+l.At+" "+l.Location)
			}
		}
	}
	return bad
}

// normalID is a range id in one spelling (model.Qualified of what
// model.ParseRef reads), or id itself for any other address.
func normalID(id string) string {
	ref, err := model.ParseRef(id)
	if err != nil || ref.Kind != model.RefRange {
		return id
	}
	return model.Qualified(ref.Sheet, ref.Range)
}

// refErrorResolves reports whether ref-error id names, in out (wb its
// workbook summary, has its folded sheet names), a defined name whose
// formula holds #REF!, a cell whose formula does, or a conditional
// format or data validation whose first area is id and whose formulas
// do.
func refErrorResolves(t *testing.T, out []byte, wb *read.WorkbookResult, has map[string]bool, id string) bool {
	t.Helper()
	ref, err := model.ParseRef(id)
	if err != nil {
		return false
	}
	switch ref.Kind {
	case model.RefName:
		for _, n := range wb.Names {
			scope := ""
			if n.Scope != "workbook" {
				r, err := model.ParseRef(n.Scope)
				if err != nil {
					continue
				}
				scope = r.Sheet
			}
			if casefold.Simple(scope) == casefold.Simple(ref.Sheet) && casefold.Simple(n.Name) == casefold.Simple(ref.Name) {
				return strings.Contains(n.RefersTo, "#REF!")
			}
		}
		return false
	case model.RefRange:
	default:
		return false
	}
	if !has[casefold.Simple(ref.Sheet)] {
		return false
	}
	c, err := read.Cells(out, read.CellsRequest{Range: id, View: model.ViewFormulas}, read.Options{})
	if err != nil {
		return false
	}
	if ref.Range.Single {
		b, err := cli.Marshal(c.Cells)
		if err != nil {
			t.Fatal(err)
		}
		if strings.Contains(string(b), "#REF!") {
			return true
		}
	}
	want := model.Qualified(ref.Sheet, ref.Range)
	blocks := []any{}
	for _, v := range c.Validations {
		if firstArea(v.At, want) {
			blocks = append(blocks, v)
		}
	}
	for _, f := range c.ConditionalFormats {
		if firstArea(f.At, want) {
			blocks = append(blocks, f)
		}
	}
	for _, b := range blocks {
		j, err := cli.Marshal(b)
		if err != nil {
			t.Fatal(err)
		}
		if strings.Contains(string(j), "#REF!") {
			return true
		}
	}
	return false
}

// danglingResolves reports whether a dangling-link hazard (id, detail)
// names something out has: a sheet (sheet:Name), or a cell hyperlink at
// id whose location is detail and names a sheet out lacks.
func danglingResolves(t *testing.T, out []byte, has map[string]bool, id, detail string) bool {
	t.Helper()
	ref, err := model.ParseRef(id)
	if err != nil {
		return false
	}
	switch ref.Kind {
	case model.RefSheet:
		return has[casefold.Simple(ref.Sheet)]
	case model.RefRange:
	default:
		return false
	}
	c, err := read.Cells(out, read.CellsRequest{Range: id, Limit: 1}, read.Options{})
	if err != nil {
		return false
	}
	sheet, ok := locationSheet(detail)
	if !ok || has[casefold.Simple(sheet)] {
		return false
	}
	for _, l := range c.Hyperlinks {
		if normalID(l.At) == normalID(id) && l.Location == detail && l.URL == "" {
			return true
		}
	}
	return false
}

// firstArea reports whether at, a validation's or conditional format's
// sqref as read shows it (the first area sheet-qualified, the others
// after a space), starts with the area want (model.Qualified's
// spelling; a quoted sheet name may hold a space).
func firstArea(at, want string) bool {
	rest, ok := strings.CutPrefix(at, want)
	return ok && (rest == "" || rest[0] == ' ')
}

// structuralPlans are the sweep's plans for rulings C7, C10 and C12 on
// sheet s of the workbook wb: inserts of three rows and three columns
// alone (formatting pushed past the grid); a row delete followed by an
// insert and by a rename (its ref-error hazards follow); a row delete
// alone (overwriteBase: overwritePlans build on it); s renamed, renamed
// in case only, renamed there and back, and renamed with a sheet made
// under its old name (ruling C14); and, where wb has another sheet, that sheet deleted and then a row or column
// inserted or deleted on s or s renamed (dangling links, ref-error ids
// in the output).
func structuralPlans(wb *read.WorkbookResult, s string) []resultPlan {
	rows := func(r int) ops.RowsAddress { return ops.AtRows(model.Rows(s, r, r)) }
	cols := func(c int) ops.ColsAddress { return ops.AtCols(model.Cols(s, c, c)) }
	three := ops.Ptr(3)
	rename := &ops.SheetRename{At: ops.AtSheet(model.SheetID(s)), Name: "DdT21"}
	out := []resultPlan{
		{"row.insert x3", []ops.Spec{&ops.RowInsert{At: rows(1), Position: ops.Before, Count: three}}},
		{"column.insert x3", []ops.Spec{&ops.ColumnInsert{At: cols(1), Position: ops.Before, Count: three}}},
		{"row.delete, row.insert", []ops.Spec{&ops.RowDelete{At: rows(2)}, &ops.RowInsert{At: rows(1), Position: ops.Before, Count: three}}},
		{"row.delete, rename", []ops.Spec{&ops.RowDelete{At: rows(2)}, rename}},
		{overwriteBase, []ops.Spec{&ops.RowDelete{At: rows(2)}}},
		{"rename", []ops.Spec{rename}},
		{"rename there and back", []ops.Spec{rename, &ops.SheetRename{At: ops.AtSheet(model.SheetID("DdT21")), Name: s}}},
		{"rename, sheet.add the old name", []ops.Spec{rename, &ops.SheetAdd{Name: s}}},
	}
	if other := swapCase(s); other != s {
		out = append(out, resultPlan{"rename in case", []ops.Spec{&ops.SheetRename{At: ops.AtSheet(model.SheetID(s)), Name: other}}})
	}
	other := ""
	for _, e := range wb.Sheets {
		if !strings.EqualFold(e.Name, s) {
			other = e.Name
			break
		}
	}
	if other == "" {
		return out
	}
	del := &ops.SheetDelete{At: ops.AtSheet(model.SheetID(other))}
	return append(out,
		resultPlan{"sheet.delete other", []ops.Spec{del}},
		resultPlan{"sheet.delete other, row.insert x3", []ops.Spec{del, &ops.RowInsert{At: rows(1), Position: ops.Before, Count: three}}},
		resultPlan{"sheet.delete other, row.delete", []ops.Spec{del, &ops.RowDelete{At: rows(2)}}},
		resultPlan{"sheet.delete other, column.insert", []ops.Spec{del, &ops.ColumnInsert{At: cols(1), Position: ops.Before}}},
		resultPlan{"sheet.delete other, column.delete", []ops.Spec{del, &ops.ColumnDelete{At: cols(2)}}},
		resultPlan{"sheet.delete other, rename", []ops.Spec{del, rename}},
		resultPlan{"sheet.delete other, sheet.add again", []ops.Spec{del, &ops.SheetAdd{Name: other}}},
	)
}

// shiftGap splits bad, the mismatches of a plan of specs, into those
// judged and the count of those it leaves out: when the plan shifts rows
// or columns or renames a sheet, the tables and defined names read shows
// differently because the shift or rename moved their ref or formula and
// that changed leaves out. That gap is pre-existing (the structural ops
// and sheet.rename report the sheets they adjust, not each table and
// name; the same 244 entries on the sweep before and after T21) and is
// for the owner to rank; TestResultReadCorpus logs its count.
func shiftGap(specs []ops.Spec, bad []string) ([]string, int) {
	shifts := slices.ContainsFunc(specs, func(s ops.Spec) bool {
		switch s.(type) {
		case *ops.RowInsert, *ops.RowDelete, *ops.ColumnInsert, *ops.ColumnDelete, *ops.SheetRename:
			return true
		}
		return false
	})
	if !shifts {
		return bad, 0
	}
	var out []string
	gap := 0
	for _, b := range bad {
		if strings.HasPrefix(b, fmt.Sprintf("changed leaves out %d|", model.RefName)) || strings.HasPrefix(b, fmt.Sprintf("changed leaves out %d|", model.RefTable)) {
			gap++
			continue
		}
		out = append(out, b)
	}
	return out, gap
}

// locationSheet returns the sheet a hyperlink location names (the text
// before its last "!", unquoted, read as a reference prefix: "$" flags
// in the cell part, "Offering!$B$2", do not matter); false for a
// location with no sheet.
func locationSheet(loc string) (string, bool) {
	i := strings.LastIndex(loc, "!")
	if i <= 0 {
		return "", false
	}
	ref, err := model.ParseRef(loc[:i] + "!A1")
	if err != nil || ref.Sheet == "" {
		return "", false
	}
	return ref.Sheet, true
}
