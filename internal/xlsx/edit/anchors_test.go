package edit

import (
	"fmt"
	"math/rand/v2"
	"slices"
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// freshAnchors reads the anchors of the sheet's current text anew.
func freshAnchors(t *testing.T, s *Sheet) []sheet.Anchor {
	t.Helper()
	text, err := s.Text()
	if err != nil {
		t.Fatal(err)
	}
	ix, err := sheet.Scan(text, sheet.ScanOptions{})
	if err != nil {
		t.Fatal(err)
	}
	return ix.Anchors()
}

// randomAnchorCell returns the XML of a cell at (row, col): a value, a
// formula, an array formula or data table (its ref sometimes unreadable)
// or a style alone.
func randomAnchorCell(r *rand.Rand, row, col int) string {
	at := formula.ColumnName(col) + strconv.Itoa(row)
	ref := at + ":" + formula.ColumnName(col+r.IntN(2)) + strconv.Itoa(row+r.IntN(3))
	switch r.IntN(7) {
	case 0:
		return `<c r="` + at + `"><v>` + strconv.Itoa(r.IntN(3)) + `</v></c>`
	case 1:
		return `<c r="` + at + `"><f>1+1</f><v>2</v></c>`
	case 2:
		return `<c r="` + at + `" s="0"/>`
	case 3:
		return `<c r="` + at + `"><f t="dataTable" ref="` + ref + `" dt2D="0" dtr="0" r1="A1"/><v>1</v></c>`
	case 4:
		return `<c r="` + at + `"><f t="array" ref="nowhere">1</f><v>1</v></c>`
	case 5:
		return `<c r="` + at + `" cm="1"><f t="array" ref="` + at + `">1</f><v>1</v></c>`
	default:
		return `<c r="` + at + `"><f t="array" ref="` + ref + `">1</f><v>1</v></c>`
	}
}

// TestAnchorsFollowEdits: after every edit of a random sequence (cells
// written, deleted, cleared and given back their first bytes, refused
// writes, and the text rewritten with rows moved) Anchors is what a scan
// of the sheet's current text finds.
func TestAnchorsFollowEdits(t *testing.T) {
	const rows, cols = 12, 4
	xlsxtest.Skip(t, func() {
		for seed := range uint64(60) {
			r := rand.New(rand.NewPCG(seed, 1)) //nolint:gosec // G404: a test's fixed seed
			base := map[[2]int]string{}
			data := ""
			for row := 1; row <= rows; row++ {
				data += fmt.Sprintf(`<row r="%d">`, row)
				for col := 1; col <= cols; col++ {
					if r.IntN(3) > 0 {
						x := randomAnchorCell(r, row, col)
						base[[2]int{row, col}] = x
						data += x
					}
				}
				data += `</row>`
			}
			w := openBook(t, xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S", Rows: data}}})
			s, err := w.Sheet("S")
			if err != nil {
				t.Fatal(err)
			}
			first := slices.Clone(s.Index().Anchors())
			ix := s.Index()
			for step := range 80 {
				row, col := 1+r.IntN(rows), 1+r.IntN(cols)
				what := ""
				switch k := r.IntN(20); {
				case k < 5:
					what, err = "delete", s.SetCell(row, col, "")
				case k < 8:
					what, err = "clear", s.ClearCell(row, col)
				case k < 12:
					what, err = "restore", s.SetCell(row, col, base[[2]int{row, col}])
				case k == 12:
					what = "refused"
					if s.SetCell(row, col, `<c r="ZZ1"><f t="array" ref="ZZ1:ZZ2">1</f></c>`) == nil {
						t.Fatal("a cell at another position was accepted")
					}
				case k == 13:
					what = "rewrite"
					var text string
					if text, err = s.Text(); err == nil {
						err = s.SetText(text)
					}
				case k == 14:
					what = "refused rewrite"
					if s.SetText("<worksheet") == nil {
						t.Fatal("a broken worksheet was accepted")
					}
				default:
					what, err = "set", s.SetCell(row, col, randomAnchorCell(r, row, col))
				}
				if err != nil {
					t.Fatalf("seed %d step %d %s %d,%d: %v", seed, step, what, row, col, err)
				}
				if got, want := s.Anchors(), freshAnchors(t, s); !slices.Equal(got, want) {
					t.Fatalf("seed %d step %d %s %d,%d:\n got %v\nwant %v", seed, step, what, row, col, got, want)
				}
			}
			if !slices.Equal(ix.Anchors(), first) {
				t.Fatalf("seed %d: the edits changed the index's own list", seed)
			}
		}
	})
}
