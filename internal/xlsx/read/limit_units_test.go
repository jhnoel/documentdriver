package read

import (
	"fmt"
	"maps"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// unitBook is a sheet S with one number in column A of rows 1..cellRows
// and tail after sheetData (merges, hyperlinks, validations, ...).
func unitBook(t *testing.T, cellRows int, tail string) []byte {
	t.Helper()
	var b strings.Builder
	for r := 1; r <= cellRows; r++ {
		fmt.Fprintf(&b, `<row r="%d"><c r="A%d"><v>%d</v></c></row>`, r, r, r)
	}
	return fx{sheets: []fxSheet{{name: "S", rows: b.String(), tail: tail}}}.zip(t)
}

// mergeTail is a mergeCells element of the areas given.
func mergeTail(areas ...string) string {
	var b strings.Builder
	b.WriteString(`<mergeCells>`)
	for _, a := range areas {
		fmt.Fprintf(&b, `<mergeCell ref="%s"/>`, a)
	}
	b.WriteString(`</mergeCells>`)
	return b.String()
}

// validationTail is a dataValidations element of whole-number
// validations at the sqrefs given.
func validationTail(sqrefs ...string) string {
	var b strings.Builder
	fmt.Fprintf(&b, `<dataValidations count="%d">`, len(sqrefs))
	for _, s := range sqrefs {
		fmt.Fprintf(&b, `<dataValidation type="whole" operator="greaterThan" sqref="%s"><formula1>0</formula1></dataValidation>`, s)
	}
	b.WriteString(`</dataValidations>`)
	return b.String()
}

// pageSet is what a read returned: cell addresses and the at of each
// list's entries.
type pageSet struct {
	cells, merges, links, validations, formats map[string]bool
}

// add records res into p.
func (p *pageSet) add(t *testing.T, res *CellsResult) {
	t.Helper()
	cells, _ := cellsJSON(t, res)
	for k := range cells {
		p.cells[k] = true
	}
	for _, m := range res.Merges {
		p.merges[m] = true
	}
	for _, h := range res.Hyperlinks {
		p.links[h.At] = true
	}
	for _, v := range res.Validations {
		p.validations[v.At] = true
	}
	for _, f := range res.ConditionalFormats {
		p.formats[f.At] = true
	}
}

// newPageSet returns an empty pageSet.
func newPageSet() *pageSet {
	return &pageSet{cells: map[string]bool{}, merges: map[string]bool{}, links: map[string]bool{}, validations: map[string]bool{}, formats: map[string]bool{}}
}

// pagedUnion reads req with limit, then follows truncated.next (as
// --range, same limit) to the end, and returns the union of the pages
// and their number. Cells are keyed by address, so a sheet's cells are
// the same set whatever page holds them. It fails when a page does not
// move forward.
func pagedUnion(t *testing.T, input []byte, req CellsRequest, opt Options) (*pageSet, int) {
	t.Helper()
	u := newPageSet()
	seen := map[string]bool{}
	pages := 0
	for {
		res, err := Cells(input, req, opt)
		if err != nil {
			t.Fatalf("Cells(%+v): %v", req, err)
		}
		pages++
		u.add(t, res)
		if res.Truncated == nil {
			return u, pages
		}
		next := res.Truncated.Next
		if seen[next] {
			t.Fatalf("next %q repeats", next)
		}
		seen[next] = true
		req = CellsRequest{Range: next, View: req.View, Limit: req.Limit}
	}
}

// sameUnion fails unless the paged union equals the unlimited read's
// sets, for the cells and for each list.
func sameUnion(t *testing.T, name string, paged, all *pageSet) {
	t.Helper()
	for _, c := range []struct {
		list      string
		got, want map[string]bool
	}{
		{"cells", paged.cells, all.cells},
		{"merges", paged.merges, all.merges},
		{"hyperlinks", paged.links, all.links},
		{"validations", paged.validations, all.validations},
		{"conditional formats", paged.formats, all.formats},
	} {
		if !maps.Equal(c.got, c.want) {
			t.Errorf("%s: paged %s %d, unlimited %d (paged %v; unlimited %v)", name, c.list, len(c.got), len(c.want), slices.Sorted(maps.Keys(c.got))[:min(5, len(c.got))], slices.Sorted(maps.Keys(c.want))[:min(5, len(c.want))])
		}
	}
}

// truncatedNote returns the text of res's truncated note, or "".
func truncatedNote(res *CellsResult) string {
	for _, n := range res.Notes {
		if n.Kind == model.NoteTruncated {
			return n.Reason
		}
	}
	return ""
}

// TestLimitCountsUnits checks the T51 rows (ruling B53): --limit counts
// cells and the list entries that begin in the rows read, each at its
// first row; the cut is at a row boundary; a cut read lists the units
// that meet the rows it returned, has truncated.next and one note per
// cut saying how many of each list it gave; paging next to the end
// gives every cell and unit (paged union equals --limit 0).
func TestLimitCountsUnits(t *testing.T) {
	var merges []string
	for r := 1; r <= 300; r++ {
		merges = append(merges, fmt.Sprintf("A%d:B%d", r, r))
	}
	many := unitBook(t, 10, mergeTail(merges...))

	t.Run("many merges", func(t *testing.T) {
		res := readCells(t, many, CellsRequest{Sheet: "sheet:S", Limit: 100})
		// Rows 1..10: a cell and a merge each (20); rows 11..90: a merge
		// each (80); row 91 would pass 100.
		if res.Cells.Len() != 10 || len(res.Merges) != 90 || res.Truncated == nil || res.Truncated.Next != "S!A91:B300" {
			t.Fatalf("cells %d, merges %d, truncated %+v; want 10, 90, S!A91:B300", res.Cells.Len(), len(res.Merges), res.Truncated)
		}
		if res.Merges[89] != "S!A90:B90" {
			t.Errorf("last merge %q, want S!A90:B90", res.Merges[89])
		}
		want := "read stopped at row 91 of 300 after 10 cells at --limit: 90 of 300 merges listed; read S!A91:B300 for the rest"
		if got := truncatedNote(res); got != want {
			t.Errorf("note %q, want %q", got, want)
		}
		all := newPageSet()
		all.add(t, readCells(t, many, CellsRequest{Sheet: "sheet:S", Limit: 0}))
		paged, pages := pagedUnion(t, many, CellsRequest{Sheet: "sheet:S", Limit: 100}, Options{})
		if pages != 4 || len(all.merges) != 300 || len(all.cells) != 10 {
			t.Errorf("pages %d, unlimited merges %d cells %d; want 4, 300, 10", pages, len(all.merges), len(all.cells))
		}
		sameUnion(t, "many merges", paged, all)
	})

	t.Run("limit 0", func(t *testing.T) {
		res := readCells(t, many, CellsRequest{Sheet: "sheet:S", Limit: 0})
		if res.Truncated != nil || len(res.Merges) != 300 || truncatedNote(res) != "" {
			t.Errorf("limit 0: truncated %+v, merges %d, note %q", res.Truncated, len(res.Merges), truncatedNote(res))
		}
	})

	t.Run("small sheet unchanged", func(t *testing.T) {
		in := unitBook(t, 100, mergeTail("A1:B1", "A50:B51", "A99:C100"))
		res := readCells(t, in, CellsRequest{Sheet: "sheet:S", Limit: DefaultLimit})
		if res.Truncated != nil || res.Cells.Len() != 100 || !slices.Equal(res.Merges, []string{"S!A1:B1", "S!A50:B51", "S!A99:C100"}) || len(res.Notes) != 0 {
			t.Errorf("small sheet: truncated %+v, cells %d, merges %v, notes %v", res.Truncated, res.Cells.Len(), res.Merges, res.Notes)
		}
	})

	t.Run("merge spanning the cut", func(t *testing.T) {
		in := unitBook(t, 10, mergeTail("A5:A8"))
		// Rows 1..4: 4; row 5: a cell and the merge (6); row 6 passes 6.
		res := readCells(t, in, CellsRequest{Sheet: "sheet:S", Limit: 6})
		if res.Cells.Len() != 5 || !slices.Equal(res.Merges, []string{"S!A5:A8"}) || res.Truncated == nil || res.Truncated.Next != "S!A6:A10" {
			t.Fatalf("page 1: cells %d, merges %v, truncated %+v", res.Cells.Len(), res.Merges, res.Truncated)
		}
		// Page 2 lists the merge again but does not count it: its five
		// cells fit 6 with no cut.
		res = readCells(t, in, CellsRequest{Range: "S!A6:A10", Limit: 6})
		if res.Cells.Len() != 5 || !slices.Equal(res.Merges, []string{"S!A5:A8"}) || res.Truncated != nil {
			t.Errorf("page 2: cells %d, merges %v, truncated %+v", res.Cells.Len(), res.Merges, res.Truncated)
		}
		res = readCells(t, in, CellsRequest{Range: "S!A6:A10", Limit: 4})
		if res.Cells.Len() != 4 || res.Truncated == nil || res.Truncated.Next != "S!A10" {
			t.Errorf("page 2 at 4: cells %d, truncated %+v; the merge begun on page 1 is not counted again", res.Cells.Len(), res.Truncated)
		}
	})

	t.Run("whole-column validation", func(t *testing.T) {
		in := unitBook(t, 10, validationTail("C1:C1048576"))
		res := readCells(t, in, CellsRequest{Sheet: "sheet:S", Limit: 6})
		if res.Cells.Len() != 5 || len(res.Validations) != 1 || res.Truncated == nil {
			t.Fatalf("page 1: cells %d, validations %d, truncated %+v", res.Cells.Len(), len(res.Validations), res.Truncated)
		}
		paged, pages := pagedUnion(t, in, CellsRequest{Sheet: "sheet:S", Limit: 6}, Options{})
		all := newPageSet()
		all.add(t, readCells(t, in, CellsRequest{Sheet: "sheet:S", Limit: 0}))
		if pages != 2 {
			t.Errorf("pages %d, want 2 (counted once, on page 1)", pages)
		}
		sameUnion(t, "whole-column validation", paged, all)
		res = readCells(t, in, CellsRequest{Range: res.Truncated.Next, Limit: 6})
		if res.Cells.Len() != 5 || len(res.Validations) != 1 || res.Truncated != nil {
			t.Errorf("page 2: cells %d, validations %d, truncated %+v; want 5, 1 (listed, not counted), none", res.Cells.Len(), len(res.Validations), res.Truncated)
		}
	})

	t.Run("one row past the limit", func(t *testing.T) {
		var sqrefs []string
		for c := 2; c <= 301; c++ {
			sqrefs = append(sqrefs, fmt.Sprintf("%s1:%s5", colName(c), colName(c)))
		}
		in := unitBook(t, 3, validationTail(sqrefs...))
		res := readCells(t, in, CellsRequest{Sheet: "sheet:S", Limit: 100})
		if res.Cells.Len() != 1 || len(res.Validations) != 300 || res.Truncated == nil || !strings.HasPrefix(res.Truncated.Next, "S!A2:") {
			t.Fatalf("cells %d, validations %d, truncated %+v; want row 1 whole: 1, 300, cut at row 2", res.Cells.Len(), len(res.Validations), res.Truncated)
		}
		if note := truncatedNote(res); !strings.HasPrefix(note, "row 1 holds 301 entries, more than --limit 100, and is read whole; read stopped at row 2 of 5") {
			t.Errorf("note %q", note)
		}
	})

	t.Run("merges below the used range", func(t *testing.T) {
		for _, cellRows := range []int{1, 0} {
			in := unitBook(t, cellRows, mergeTail("A50:B50", "A60:B60"))
			all := readCells(t, in, CellsRequest{Sheet: "sheet:S", Limit: 0})
			if !slices.Equal(all.Merges, []string{"S!A50:B50", "S!A60:B60"}) {
				t.Errorf("%d cells: merges %v", cellRows, all.Merges)
			}
			// With the cell, page 1 is row 1 (the merge at row 50 would
			// pass 1); without it, page 1 is the merge at row 50.
			res := readCells(t, in, CellsRequest{Sheet: "sheet:S", Limit: 1})
			if res.Truncated == nil || len(res.Merges) != 1-cellRows {
				t.Fatalf("%d cells, limit 1: merges %v, truncated %+v", cellRows, res.Merges, res.Truncated)
			}
			full := newPageSet()
			full.add(t, all)
			paged, _ := pagedUnion(t, in, CellsRequest{Sheet: "sheet:S", Limit: 1}, Options{})
			sameUnion(t, fmt.Sprintf("%d cells", cellRows), paged, full)
		}
	})

	t.Run("exactly the limit", func(t *testing.T) {
		in := unitBook(t, 4, mergeTail("A5:B5"))
		res := readCells(t, in, CellsRequest{Sheet: "sheet:S", Limit: 5})
		if res.Truncated != nil || len(res.Merges) != 1 || truncatedNote(res) != "" {
			t.Errorf("5 entries at --limit 5: truncated %+v, merges %v", res.Truncated, res.Merges)
		}
	})

	t.Run("range reads count the same", func(t *testing.T) {
		res := readCells(t, many, CellsRequest{Range: "S!A1:B300", Limit: 100})
		if res.Cells.Len() != 10 || len(res.Merges) != 90 || res.Truncated == nil || res.Truncated.Next != "S!A91:B300" {
			t.Errorf("range: cells %d, merges %d, truncated %+v", res.Cells.Len(), len(res.Merges), res.Truncated)
		}
		res = readCells(t, many, CellsRequest{Range: "S!1:300", Limit: 100})
		if res.Truncated == nil || res.Truncated.Next != "S!91:300" {
			t.Errorf("rows range: truncated %+v", res.Truncated)
		}
	})

	t.Run("output budget counts the lists", func(t *testing.T) {
		in := unitBook(t, 0, mergeTail(merges...))
		res, err := Cells(in, CellsRequest{Sheet: "sheet:S", Limit: 0}, Options{MaxOutput: 1000})
		if err != nil {
			t.Fatal(err)
		}
		note := truncatedNote(res)
		if res.Truncated == nil || len(res.Merges) == 0 || len(res.Merges) >= 300 || !strings.Contains(note, "at the 0 MiB output limit") {
			t.Fatalf("lists past the budget: merges %d, truncated %+v, note %q", len(res.Merges), res.Truncated, note)
		}
		paged, _ := pagedUnion(t, in, CellsRequest{Sheet: "sheet:S", Limit: 0}, Options{MaxOutput: 1000})
		all := newPageSet()
		all.add(t, readCells(t, in, CellsRequest{Sheet: "sheet:S", Limit: 0}))
		sameUnion(t, "output budget", paged, all)
	})
}

// TestLimitUnitsTakeRowsBack checks a cut the units move before the
// scan's: the cells, the --detail styles regions and the --group groups
// of the rows past it are taken back, and the next page starts there.
func TestLimitUnitsTakeRowsBack(t *testing.T) {
	var rows strings.Builder
	var merges []string
	for r := 1; r <= 10; r++ {
		fmt.Fprintf(&rows, `<row r="%d"><c r="A%d" s="1"><v>45000</v></c><c r="B%d"><f t="shared" si="0"%s>A%d+1</f><v>1</v></c></row>`, r, r, r, map[bool]string{true: ` ref="B1:B10"`, false: ""}[r == 1], r)
		merges = append(merges, fmt.Sprintf("D%d:E%d", r, r))
	}
	in := fx{xfs: []int{0, 14}, sheets: []fxSheet{{name: "S", rows: rows.String(), tail: mergeTail(merges...)}}}.zip(t)
	// Each row: two cells and a merge; 25 allows 8 rows (24).
	res := readCells(t, in, CellsRequest{Sheet: "sheet:S", Limit: 25, Styles: true})
	if res.Cells.Len() != 16 || len(res.Merges) != 8 || res.Truncated == nil || res.Truncated.Next != "S!A9:E10" {
		t.Fatalf("cells %d, merges %d, truncated %+v; want 16, 8, S!A9:E10", res.Cells.Len(), len(res.Merges), res.Truncated)
	}
	if res.Styles == nil || len(*res.Styles) != 1 || (*res.Styles)[0].At != "S!A1:A8" {
		t.Errorf("styles %+v; want one region S!A1:A8", res.Styles)
	}
	// The formulas view shows only column B: a cell and a merge a row.
	res = readCells(t, in, CellsRequest{Sheet: "sheet:S", View: model.ViewFormulas, Group: true, Limit: 17})
	if len(res.Groups) != 1 || res.Groups[0].At != "S!B1:B8" || res.Truncated == nil {
		t.Errorf("groups %+v, truncated %+v; want one group S!B1:B8", res.Groups, res.Truncated)
	}
}
