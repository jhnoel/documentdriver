package read

import (
	"os"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
)

// unionCounts is what TestLimitPagedUnionCorpus found in one file.
type unionCounts struct {
	sheets, pages int
}

// TestLimitPagedUnionCorpus is ruling B53's law on the corpus: for every
// worksheet whose unlimited read returns more than DefaultLimit entries
// (cells plus merges, hyperlinks, validations and conditional formats),
// reading with the default limit and following truncated.next to the end
// returns the same cells and the same entries of each list as --limit 0.
func TestLimitPagedUnionCorpus(t *testing.T) {
	dir := xlsxCorpus(t)
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	files := corpustest.Files(corpusFiles(dir), dir)
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *unionCounts) {
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		wb, err := Workbook(input, Options{})
		if err != nil {
			return // the corpus sweep reports unreadable workbooks
		}
		for _, sh := range wb.Sheets {
			all, err := Cells(input, CellsRequest{Sheet: sh.ID, Limit: 0}, Options{})
			if err != nil || all.Truncated != nil {
				continue // unreadable, or past the output budget: not this law's
			}
			entries := all.Cells.Len() + len(all.Merges) + len(all.Hyperlinks) + len(all.Validations) + len(all.ConditionalFormats)
			if entries <= DefaultLimit {
				continue
			}
			want := newPageSet()
			want.add(t, all)
			got, pages := pagedUnion(t, input, CellsRequest{Sheet: sh.ID, Limit: DefaultLimit}, Options{})
			sameUnion(t, sh.ID, got, want)
			r.sheets++
			r.pages += pages
		}
	})
	if corpustest.Sharded() {
		return
	}
	sheets, pages := 0, 0
	for _, r := range res {
		sheets += r.Value.sheets
		pages += r.Value.pages
	}
	t.Logf("paged union: %d sheets over %d entries, %d pages", sheets, DefaultLimit, pages)
	if sheets == 0 {
		t.Error("no corpus sheet has more entries than the default limit")
	}
}
