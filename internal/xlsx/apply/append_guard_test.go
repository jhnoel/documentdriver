package apply

import (
	"fmt"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// An entry a plan appends to a list (formats, differential formats)
// never lands on an index that a reference of the workbook names
// without an entry, the input's or a copy's the plan made (ruling C18,
// generalising C13): the reference would take the plan's entry. The
// append is refused, unreadable_target at the op's field; an append
// that lands on no such index applies.

// styleBook is a workbook with one cellXfs entry whose sheet Budget's
// A1 names cellXfs entry s, and a clean sheet Other.
func styleBook(s string) xlsxtest.Book {
	return xlsxtest.Book{Sheets: []xlsxtest.Sheet{
		{Name: "Budget", Rows: `<row r="1"><c r="A1" s="` + s + `"><v>1</v></c></row>`},
		{Name: "Other", Rows: `<row r="1"><c r="A1"><v>2</v></c></row>`},
	}}
}

// formatOp is range.format of at, bold.
func formatOp(at string) ops.Spec {
	return &ops.RangeFormat{At: ops.AtRange(at), Bold: ops.Ptr(true)}
}

// xfDetail is the refusal's detail for cellXfs entry 1 named by
// styleBook("1")'s A1.
const xfDetail = "a cell, row or column style of the input names cellXfs entry 1, which does not exist (style 1 at Budget!A1 with 1 cell formats); the tool does not add a cell format there"

// cellXfsCount returns the output's cellXfs count attribute.
func cellXfsCount(t *testing.T, data []byte) string {
	t.Helper()
	m := regexp.MustCompile(`<cellXfs count="(\d+)"`).FindStringSubmatch(partOf(t, data, "xl/styles.xml"))
	if m == nil {
		t.Fatal("no cellXfs count")
	}
	return m[1]
}

// TestXfAppendDangling (ruling C18): with one cellXfs entry and a cell
// naming entry 1, a range.format whose new entry would be 1 is refused
// at its at, and so is a cell.set of a date whose date format would be
// entry 1, also when the plan has copied the sheet and cleared the
// source's cell (the copy names it); with the dangling index past the
// landing one, the first append applies and the one landing on it is
// refused.
func TestXfAppendDangling(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in := writeBook(t, styleBook("1"))
		wantDxfRefused(t, "range.format", in, "ops[0].at", xfDetail, formatOp("Other!A1"))
		wantDxfRefused(t, "cell.set date", in, "ops[0].at", xfDetail,
			&ops.CellSet{At: ops.AtCell("Other!B1"), Value: ops.DateOf("2024-03-01")})
		wantDxfRefused(t, "only the copy names it", in, "ops[2].at", xfDetail,
			&ops.SheetDuplicate{At: ops.AtSheet(model.SheetID("Budget")), Name: "Copy"},
			&ops.RangeClear{At: ops.AtRange("Budget!A1")},
			formatOp("Other!A1"))

		in = writeBook(t, styleBook("2"))
		res, data := runPlan(t, in, formatOp("Other!A1"))
		if res.Saved == "" || cellXfsCount(t, data) != "2" {
			t.Errorf("landing on 1 with 2 dangling: saved %q, cellXfs count %s; want saved, 2", res.Saved, cellXfsCount(t, data))
		}
		wantDxfRefused(t, "second append on 2", in, "ops[1].at",
			"a cell, row or column style of the input names cellXfs entry 2, which does not exist (style 2 at Budget!A1 with 1 cell formats); the tool does not add a cell format there",
			formatOp("Other!A1"), &ops.RangeFormat{At: ops.AtRange("Other!B1"), Italic: ops.Ptr(true)})
	})
}

// TestXfAppendClean (ruling C18): with no dangling reference at the
// landing index, range.format and a cell.set of a date apply and each
// adds its entry.
func TestXfAppendClean(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in := writeBook(t, styleBook("0"))
		for _, tc := range []struct {
			name string
			op   ops.Spec
		}{
			{"range.format", formatOp("Other!A1")},
			{"cell.set date", &ops.CellSet{At: ops.AtCell("Other!B1"), Value: ops.DateOf("2024-03-01")}},
		} {
			res, data := runPlan(t, in, tc.op)
			if res.Saved == "" || cellXfsCount(t, data) != "2" {
				t.Errorf("%s: saved %q, cellXfs count %s; want saved, 2", tc.name, res.Saved, cellXfsCount(t, data))
			}
		}
	})
}

// TestDxfAppendDanglingCopy (ruling C18): a copy's dangling dxfId
// blocks the append like the input's, also when the plan has removed
// the source's rule so that only the copy names the entry; with the
// dangling id past the landing index the append applies.
func TestDxfAppendDanglingCopy(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, danglingBook("2"))
		dup := &ops.SheetDuplicate{At: ops.AtSheet(model.SheetID("Other")), Name: "Copy"}
		const detail = "a conditional format the plan does not edit names dxfs entry 2, which does not exist; the tool does not add a format there"
		wantDxfRefused(t, "copy and source", in, "ops[1].rules[0].dxf", detail, dup, setCF("Budget!J1:J5", madeDxfA))
		wantDxfRefused(t, "only the copy", in, "ops[2].rules[0].dxf", detail, dup, deleteCF("Other!A1:A5"), setCF("Budget!J1:J5", madeDxfA))

		in, _ = hlWrite(t, danglingBook("5"))
		res, data := runPlan(t, in, dup, setCF("Budget!J1:J5", madeDxfA))
		if count, dxfs := dxfsOf(t, data); res.Saved == "" || count != "3" || len(dxfs) != 3 {
			t.Errorf("landing on 2 with 5 dangling: saved %q, dxfs count %s, %d entries; want saved, 3, 3", res.Saved, count, len(dxfs))
		}
	})
}

// TestXfAppendManyDangling (ruling C18): a sheet naming more distinct
// missing cellXfs entries than the integrity check keeps by value (256
// a part) is judged at the op from the workbook itself: an append on
// an index no style names applies, and one on an index a style names
// is refused, naming it, also when the check did not keep that index
// (entry 1 named last, after 398 others).
func TestXfAppendManyDangling(t *testing.T) {
	xlsxtest.Skip(t, func() {
		// book names styles first, first-1, ..., last, one a row.
		book := func(first, last int) string {
			var rows strings.Builder
			for r, s := 1, first; s != last-1; r, s = r+1, s-1 {
				fmt.Fprintf(&rows, `<row r="%d"><c r="A%d" s="%d"><v>1</v></c></row>`, r, r, s)
			}
			b := styleBook("0")
			b.Sheets[0].Rows = rows.String()
			return writeBook(t, b)
		}
		res, data := runPlan(t, book(399, 2), formatOp("Other!A1"))
		if res.Saved == "" || cellXfsCount(t, data) != "2" {
			t.Errorf("1 not named: saved %q, cellXfs count %s; want saved, 2", res.Saved, cellXfsCount(t, data))
		}
		wantDxfRefused(t, "1 named", book(399, 1), "ops[0].at",
			"a cell, row or column style of the input names cellXfs entry 1, which does not exist (style 1 at Budget!A399 with 1 cell formats); the tool does not add a cell format there",
			formatOp("Other!A1"))
	})
}

// TestXfAppendAfterRemove: the cellXfs guard judges the workbook as
// the plan has left it at the op, as the dxfs guard does (one rule). A
// plan that deletes the sheet or the row holding the dangling style
// first appends at its index; one that copied the sheet first is still
// refused, the detail naming the copy's cell.
func TestXfAppendAfterRemove(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in := writeBook(t, styleBook("1"))
		for _, tc := range []struct {
			name   string
			remove ops.Spec
		}{
			{"sheet.delete", &ops.SheetDelete{At: ops.AtSheet(model.SheetID("Budget"))}},
			{"row.delete", &ops.RowDelete{At: ops.AtRows("Budget!1:1")}},
		} {
			res, data := runPlan(t, in, tc.remove, formatOp("Other!A1"))
			if res.Saved == "" || cellXfsCount(t, data) != "2" {
				t.Errorf("%s first: saved %q, cellXfs count %s; want saved, 2", tc.name, res.Saved, cellXfsCount(t, data))
			}
		}
		wantDxfRefused(t, "copied, then the source deleted", in, "ops[2].at",
			"a cell, row or column style of the input names cellXfs entry 1, which does not exist (style 1 at Copy!A1 with 1 cell formats); the tool does not add a cell format there",
			&ops.SheetDuplicate{At: ops.AtSheet(model.SheetID("Budget")), Name: "Copy"},
			&ops.SheetDelete{At: ops.AtSheet(model.SheetID("Budget"))},
			formatOp("Other!A1"))
	})
}

// TestXfAppendRowColStyles (ruling C18): a row's s and a column's
// style that name a missing cellXfs entry block an append there like a
// cell's, the detail naming the row or the column.
func TestXfAppendRowColStyles(t *testing.T) {
	xlsxtest.Skip(t, func() {
		row := styleBook("0")
		row.Sheets[0].Rows = `<row r="3" s="1" customFormat="1"><c r="A3"><v>1</v></c></row>`
		wantDxfRefused(t, "row", writeBook(t, row), "ops[0].at",
			"a cell, row or column style of the input names cellXfs entry 1, which does not exist (style 1 at Budget!row 3 with 1 cell formats); the tool does not add a cell format there",
			formatOp("Other!A1"))
		col := styleBook("0")
		col.Sheets[0].Head = `<cols><col min="3" max="4" width="9" style="1"/></cols>`
		wantDxfRefused(t, "column", writeBook(t, col), "ops[0].at",
			"a cell, row or column style of the input names cellXfs entry 1, which does not exist (style 1 at Budget!column 3 with 1 cell formats); the tool does not add a cell format there",
			formatOp("Other!A1"))
	})
}
