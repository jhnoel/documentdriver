package apply

import (
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/render"
	"github.com/jhnoel/documentdriver/internal/soffice"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// hiddenSlidesPDF is LibreOffice's PDF export with hidden slides, so that
// a table on a hidden slide is rendered too.
const hiddenSlidesPDF = `pdf:impress_pdf_Export:{"ExportHiddenSlides":{"type":"boolean","value":"true"}}`

// cellMarker is the text the render check writes into the k-th table's
// first cell: a word LibreOffice's PDF text keeps whole.
func cellMarker(k int) string { return "DDCELL" + strconv.Itoa(k) + "Q" }

// renderedText converts the deck at path to PDF with LibreOffice and
// returns the PDF's text (pdftotext) with every space and line break
// removed, so that a word a narrow cell wraps is still found whole.
func renderedText(t *testing.T, r *render.Renderer, pdftotext, path string) (string, error) {
	t.Helper()
	pdf, err := r.Convert(path, "deck.pptx", hiddenSlidesPDF, 3*time.Minute)
	if err != nil {
		return "", err
	}
	txt := filepath.Join(t.TempDir(), "deck.txt")
	if _, err := soffice.Run(time.Minute, "", pdftotext, pdf, txt); err != nil {
		t.Fatal(err)
	}
	b, err := os.ReadFile(txt) //nolint:gosec // G304: the test's own temporary file
	if err != nil {
		t.Fatal(err)
	}
	return strings.Join(strings.Fields(string(b)), ""), nil
}

// renderTools returns a LibreOffice renderer and pdftotext, or skips.
func renderTools(t *testing.T) (*render.Renderer, string) {
	t.Helper()
	r, err := render.New(os.Getenv("PPTX_SOFFICE"))
	if err != nil {
		t.Skipf("no LibreOffice: %v", err)
	}
	t.Cleanup(func() { r.Close() })
	pdftotext := soffice.Find("", "pdftotext", "/opt/homebrew/bin/pdftotext", "/usr/local/bin/pdftotext")
	if pdftotext == "" {
		t.Skip("no pdftotext")
	}
	return r, pdftotext
}

// setFirstCells writes cellMarker(k) into the first cell read shows html
// for of the k-th table of the deck at path, in one plan, in place, and
// returns the number of tables written. The marker is 1 pt, the least
// size a run takes, so that it fits a cell a letter or two wide without
// growing the row: at the cell's own size it can wrap a letter a line
// past the slide's edge, where the PDF crops it.
func setFirstCells(t *testing.T, path string) int {
	t.Helper()
	vals, err := lawCells(path)
	if err != nil {
		t.Fatal(err)
	}
	firsts := firstCells(vals)
	var ops []laws.Op
	for k, v := range firsts {
		ops = append(ops, lawTextSet(v.Target.Addr, `<p><span style="font-size:1pt">`+cellMarker(k)+"</span></p>"))
	}
	if len(ops) == 0 {
		return 0
	}
	if err := lawPlanApply(path, path, ops); err != nil {
		t.Fatal(err)
	}
	return len(ops)
}

// TestTableCellsLibreOffice: after text.set on the first cell of each
// table of the merged fixture, LibreOffice renders the new text. A render
// check, not proof that PowerPoint opens the file (no PowerPoint run); it
// skips without LibreOffice or pdftotext.
func TestTableCellsLibreOffice(t *testing.T) {
	r, pdftotext := renderTools(t)
	renderCells(t, r, pdftotext, []string{pptxtest.Deck(t, pptxtest.MergedTableSlide())})
}

// TestTableCellsLibreOfficeNarrow is TestTableCellsLibreOffice on narrow
// cells, as corpus decks have them. A marker at a narrow cell's own size
// wraps, and the check fails where LibreOffice did render it: in a row
// of six columns 16 pt wide, pdftotext reads the wrapped marker's lines
// interleaved with the other cells' (markitdown's test.pptx, with 106.7 pt
// columns, did the same); in a first column 14.6 pt wide on a row 14 pt
// high at the slide's bottom edge (apache-poi's HowWeRefactor.pptx
// slide16), the marker wraps a letter a line and grows the row past the
// page, which the PDF crops.
func TestTableCellsLibreOfficeNarrow(t *testing.T) {
	r, pdftotext := renderTools(t)
	var row strings.Builder
	for c := 1; c <= 6; c++ {
		row.WriteString(pptxtest.Cell("", pptxtest.CellText(1, c)))
	}
	wrapped := pptxtest.TblPr + "<a:tblGrid>" + strings.Repeat(`<a:gridCol w="203200"/>`, 6) + "</a:tblGrid>" +
		pptxtest.Row(row.String()) + pptxtest.Row(row.String())
	edge := pptxtest.TblPr + `<a:tblGrid><a:gridCol w="185547"/><a:gridCol w="185547"/></a:tblGrid>` +
		`<a:tr h="177800">` + pptxtest.Cell("", "x") + pptxtest.Cell("", "y") + `</a:tr>`
	edgeFrame := strings.Replace(pptxtest.TableFrame(3, edge), `<a:off x="914400" y="1371600"/>`, `<a:off x="914400" y="6400800"/>`, 1)
	renderCells(t, r, pdftotext, []string{
		pptxtest.Deck(t, pptxtest.Slide(pptxtest.Shape(2, "Title"), pptxtest.TableFrame(3, wrapped))),
		pptxtest.Deck(t, pptxtest.Slide(pptxtest.Shape(2, "Title"), edgeFrame)),
	})
}

// TestTableCellsLibreOfficeCorpus is TestTableCellsLibreOffice on every
// deck of PPTX_CORPUS with a table cell. A deck LibreOffice cannot
// convert before the write either is counted, not failed.
func TestTableCellsLibreOfficeCorpus(t *testing.T) {
	decks := testdeck.Corpus(t)
	r, pdftotext := renderTools(t)
	renderCells(t, r, pdftotext, decks)
}

// renderCells writes a marker into the first cell of every table of each
// deck with a table cell and finds each marker in LibreOffice's PDF text.
func renderCells(t *testing.T, r *render.Renderer, pdftotext string, decks []string) {
	t.Helper()
	rendered, tables, crashed := 0, 0, 0
	for _, src := range decks {
		vals, err := lawCells(src)
		if err != nil || len(vals) == 0 {
			continue
		}
		path := laws.Private(t, src)
		n := setFirstCells(t, path)
		text, err := renderedText(t, r, pdftotext, path)
		if err != nil {
			// LibreOffice failing on the output is a failure only when
			// it converts the input.
			if _, inErr := renderedText(t, r, pdftotext, src); inErr == nil {
				t.Errorf("%s: LibreOffice converts the input but not the output: %v", src, err)
			} else {
				crashed++
				t.Logf("%s: LibreOffice cannot convert the input either: %v", src, inErr)
			}
			continue
		}
		for k := range n {
			if !strings.Contains(text, cellMarker(k)) {
				t.Errorf("%s: table %d's first cell does not render %s", src, k+1, cellMarker(k))
			}
		}
		rendered++
		tables += n
	}
	t.Logf("rendered %d decks, %d tables; %d decks LibreOffice cannot convert", rendered, tables, crashed)
	if rendered == 0 {
		t.Error("no deck rendered")
	}
}

// TestTableShapeLibreOffice: after a row and a column are inserted into
// the merged fixture (inside its row span and its column span) and a row
// and a column of the block fixture are deleted, LibreOffice renders a
// marker written into a new cell and the text of every kept cell, and
// not the text of a deleted one. A
// render check, not proof that PowerPoint opens the file (no PowerPoint
// run); it skips without LibreOffice or pdftotext.
func TestTableShapeLibreOffice(t *testing.T) {
	r, pdftotext := renderTools(t)
	for _, c := range []struct {
		slide      []byte
		ops        []laws.Op
		want, gone []string
	}{
		{pptxtest.MergedTableSlide(), []laws.Op{
			map[string]any{"op": "row.insert", "at": "slide1/s3/row:2", "position": "after"},
			map[string]any{"op": "column.insert", "at": "slide1/s3/column:1", "position": "after"},
			map[string]any{"op": "text.set", "at": "slide1/s3/row:3/cell:1", "html": "<p>NEWROWQ</p>"},
			map[string]any{"op": "text.set", "at": "slide1/s3/row:2/cell:2", "html": "<p>NEWCOLQ</p>"},
		}, []string{"NEWROWQ", "NEWCOLQ", "Wide", "r1c3", "r2c1", "r2c2", "Tall"}, nil},
		{blockSlide(), []laws.Op{
			map[string]any{"op": "row.delete", "at": "slide1/s3/row:2"},
			map[string]any{"op": "column.delete", "at": "slide1/s3/column:2"},
		}, []string{"Block", "r1c3", "r3c1", "r3c3"}, []string{"r2c3", "r3c2"}},
	} {
		path := pptxtest.Deck(t, c.slide)
		if err := lawPlanApply(path, path, c.ops); err != nil {
			t.Fatal(err)
		}
		text, err := renderedText(t, r, pdftotext, path)
		if err != nil {
			t.Fatal(err)
		}
		for _, w := range c.want {
			if !strings.Contains(text, w) {
				t.Errorf("%v: %s is not rendered in %q", c.ops[0], w, text)
			}
		}
		for _, g := range c.gone {
			if strings.Contains(text, g) {
				t.Errorf("%v: deleted %s is rendered in %q", c.ops[0], g, text)
			}
		}
	}
}
