// Package pptxtest builds small slides for the pptx tests (model, view,
// ops, apply, laws, cmd/pptx) on top of internal/testdeck's minimal deck.
// It is imported only by tests. The table markup follows what PowerPoint
// writes for an inserted table (a p:graphicFrame holding an a:tbl, as
// in the corpus decks); every cell's text is authored by the builders.
package pptxtest

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// slideOpen and slideClose wrap a slide's objects: a p:sld with the
// minimal deck's namespaces and an empty group frame.
const (
	slideOpen = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` +
		`<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">` +
		`<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>`
	slideClose = `</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>`
)

// Slide returns a slide holding the given objects' markup, in paint
// order.
func Slide(objects ...string) []byte {
	return []byte(slideOpen + strings.Join(objects, "") + slideClose)
}

// Deck returns the path of a fresh minimal deck whose only slide is
// slide.
func Deck(t testing.TB, slide []byte) string {
	t.Helper()
	return testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": slide})
}

// Shape returns a rectangle with id and one paragraph of text.
func Shape(id int, text string) string {
	s := strconv.Itoa(id)
	return `<p:sp><p:nvSpPr><p:cNvPr id="` + s + `" name="Shape ` + s + `"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>` +
		`<p:spPr><a:xfrm><a:off x="457200" y="457200"/><a:ext cx="2286000" cy="457200"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>` +
		`<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>` + text + `</a:t></a:r></a:p></p:txBody></p:sp>`
}

// TableFrame returns a table frame with id whose a:tbl content (its
// a:tblPr, a:tblGrid and a:tr elements) is tbl.
func TableFrame(id int, tbl string) string {
	s := strconv.Itoa(id)
	return `<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="` + s + `" name="Table ` + s + `"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>` +
		`<p:xfrm><a:off x="914400" y="1371600"/><a:ext cx="6096000" cy="1112520"/></p:xfrm>` +
		`<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl>` + tbl + `</a:tbl></a:graphicData></a:graphic></p:graphicFrame>`
}

// TblPr is the a:tblPr PowerPoint writes for a new table (the medium
// style 2, accent 1 table style, header row and banded rows).
const TblPr = `<a:tblPr firstRow="1" bandRow="1"><a:tableStyleId>{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}</a:tableStyleId></a:tblPr>`

// Grid returns an a:tblGrid of n columns, each 2032000 EMU (160 pt) wide.
func Grid(n int) string {
	return `<a:tblGrid>` + strings.Repeat(`<a:gridCol w="2032000"/>`, n) + `</a:tblGrid>`
}

// Cell returns an a:tc with attrs (` gridSpan="2"`, or "") and one
// paragraph of text, as PowerPoint writes a cell.
func Cell(attrs, text string) string {
	return `<a:tc` + attrs + `><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" dirty="0"/><a:t>` + text + `</a:t></a:r><a:endParaRPr lang="en-US" dirty="0"/></a:p></a:txBody><a:tcPr/></a:tc>`
}

// EmptyCell returns an a:tc with attrs and an empty text body, as
// PowerPoint writes an empty cell (or one a span covers).
func EmptyCell(attrs string) string {
	return `<a:tc` + attrs + `><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US" dirty="0"/></a:p></a:txBody><a:tcPr/></a:tc>`
}

// Row returns an a:tr of height 370840 EMU (29.2 pt) holding cells.
func Row(cells ...string) string {
	return `<a:tr h="370840">` + strings.Join(cells, "") + `</a:tr>`
}

// CellText is the text TableSlide puts in row r, cell c (1-based).
func CellText(r, c int) string { return "r" + strconv.Itoa(r) + "c" + strconv.Itoa(c) }

// TableSlide returns a slide with a shape s2 ("Title") and a table frame
// s3 of rows by cols cells, cell (r, c) holding CellText(r, c).
func TableSlide(rows, cols int) []byte {
	var b strings.Builder
	b.WriteString(TblPr + Grid(cols))
	for r := 1; r <= rows; r++ {
		b.WriteString(`<a:tr h="370840">`)
		for c := 1; c <= cols; c++ {
			b.WriteString(Cell("", CellText(r, c)))
		}
		b.WriteString(`</a:tr>`)
	}
	return Slide(Shape(2, "Title"), TableFrame(3, b.String()))
}

// MergedTableSlide returns a slide with a shape s2 and a 3 by 3 table
// frame s3: row 1 cell 1 spans two columns (cell 2 is merged away), row
// 2 cell 3 spans two rows (row 3 cell 3 is merged away), row 3 cell 1 is
// empty and row 3 cell 2 has no text body.
func MergedTableSlide() []byte {
	tbl := TblPr + Grid(3) +
		Row(Cell(` gridSpan="2"`, "Wide"), EmptyCell(` hMerge="1"`), Cell("", "r1c3")) +
		Row(Cell("", "r2c1"), Cell("", "r2c2"), Cell(` rowSpan="2"`, "Tall")) +
		Row(EmptyCell(""), `<a:tc><a:tcPr/></a:tc>`, EmptyCell(` vMerge="1"`))
	return Slide(Shape(2, "Title"), TableFrame(3, tbl))
}
