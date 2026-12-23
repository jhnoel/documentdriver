package apply

import (
	"bytes"
	"errors"
	"fmt"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
)

// Row and column inserts and deletes end to end through Run, on
// pptxtest.MergedTableSlide (mergedTable): row 1 cell 1 spans two
// columns, row 2 cell 3 spans two rows, row 3 cell 2 has no text body.
// Expected values are derived by hand from the fixture's markup: a new
// cell shows "<p></p>" (its first paragraph's a:endParaRPr kept, or a
// new empty body), a new row is 29.2 pt and a new column 160 pt.

// Cells of the merged fixture as read shows them, and an empty new cell.
const (
	cWide  = `{"html":"<p lang=\"en-US\">Wide</p>","column_span":2}`
	cMrg   = `{"merged":true}`
	cR1C3  = `{"html":"<p lang=\"en-US\">r1c3</p>"}`
	cR2C1  = `{"html":"<p lang=\"en-US\">r2c1</p>"}`
	cR2C2  = `{"html":"<p lang=\"en-US\">r2c2</p>"}`
	cTall  = `{"html":"<p lang=\"en-US\">Tall</p>","row_span":2}`
	cEmpty = `{"html":"<p></p>"}`
	cNone  = `{}`
)

// shapeTable returns the merged fixture's table as read shows it with
// box height h, width w, the column widths and row heights given and
// the cells' rows.
func shapeTable(w, h string, cols, rows string, cells ...[]string) string {
	var r []string
	for _, row := range cells {
		r = append(r, "["+strings.Join(row, ",")+"]")
	}
	return `{"id":"slide1/s3","kind":"other","type":"table","name":"Table 3","box":[72,108,` + w + `,` + h + `],` +
		`"cols":[` + cols + `],"rows":[` + rows + `],"cells":[` + strings.Join(r, ",") + `]}`
}

// TestTableShape: each row and column operation on the merged fixture
// reads back with the expected grid, spans and frame size, changed
// lists the table as read shows it, and the plan's undo pair writes
// nothing.
func TestTableShape(t *testing.T) {
	const c3, r3 = "160,160,160", "29.2,29.2,29.2"
	for _, c := range []struct {
		name, ops, want string
	}{
		{"row inside a row span", `{"op":"row.insert","at":"slide1/s3/row:2","position":"after"}`,
			shapeTable("480", "116.8", c3, "29.2,29.2,29.2,29.2",
				[]string{cWide, cMrg, cR1C3},
				[]string{cR2C1, cR2C2, strings.Replace(cTall, `"row_span":2`, `"row_span":3`, 1)},
				[]string{cEmpty, cEmpty, cMrg},
				[]string{cEmpty, cNone, cMrg})},
		{"two rows inside a row span", `{"op":"row.insert","at":"slide1/s3/row:2","position":"after","count":2}`,
			shapeTable("480", "146", c3, "29.2,29.2,29.2,29.2,29.2",
				[]string{cWide, cMrg, cR1C3},
				[]string{cR2C1, cR2C2, strings.Replace(cTall, `"row_span":2`, `"row_span":4`, 1)},
				[]string{cEmpty, cEmpty, cMrg},
				[]string{cEmpty, cEmpty, cMrg},
				[]string{cEmpty, cNone, cMrg})},
		{"row before a row span", `{"op":"row.insert","at":"slide1/s3/row:2","position":"before"}`,
			shapeTable("480", "116.8", c3, "29.2,29.2,29.2,29.2",
				[]string{cWide, cMrg, cR1C3},
				[]string{cEmpty, cEmpty, cEmpty},
				[]string{cR2C1, cR2C2, cTall},
				[]string{cEmpty, cNone, cMrg})},
		{"row after a column span, merges not copied", `{"op":"row.insert","at":"slide1/s3/row:1","position":"before"}`,
			shapeTable("480", "116.8", c3, "29.2,29.2,29.2,29.2",
				[]string{cEmpty, cEmpty, cEmpty},
				[]string{cWide, cMrg, cR1C3},
				[]string{cR2C1, cR2C2, cTall},
				[]string{cEmpty, cNone, cMrg})},
		{"row after the last, from merged and bodiless cells", `{"op":"row.insert","at":"slide1/s3/row:3","position":"after"}`,
			shapeTable("480", "116.8", c3, "29.2,29.2,29.2,29.2",
				[]string{cWide, cMrg, cR1C3},
				[]string{cR2C1, cR2C2, cTall},
				[]string{cEmpty, cNone, cMrg},
				[]string{cEmpty, cEmpty, cEmpty})},
		{"delete the last row of a row span", `{"op":"row.delete","at":"slide1/s3/row:3"}`,
			shapeTable("480", "58.4", c3, "29.2,29.2",
				[]string{cWide, cMrg, cR1C3},
				[]string{cR2C1, cR2C2, `{"html":"<p lang=\"en-US\">Tall</p>"}`})},
		{"delete a whole row span", `{"op":"row.delete","at":"slide1/s3/row:2","count":2}`,
			shapeTable("480", "29.2", c3, "29.2",
				[]string{cWide, cMrg, cR1C3})},
		{"column inside a column span", `{"op":"column.insert","at":"slide1/s3/column:1","position":"after"}`,
			shapeTable("640", "87.6", "160,160,160,160", r3,
				[]string{strings.Replace(cWide, `"column_span":2`, `"column_span":3`, 1), cMrg, cMrg, cR1C3},
				[]string{cR2C1, cEmpty, cR2C2, cTall},
				[]string{cEmpty, cEmpty, cNone, cMrg})},
		{"column after a column span, from merged and bodiless cells", `{"op":"column.insert","at":"slide1/s3/column:2","position":"after"}`,
			shapeTable("640", "87.6", "160,160,160,160", r3,
				[]string{cWide, cMrg, cEmpty, cR1C3},
				[]string{cR2C1, cR2C2, cEmpty, cTall},
				[]string{cEmpty, cNone, cEmpty, cMrg})},
		{"two columns before the first", `{"op":"column.insert","at":"slide1/s3/column:1","position":"before","count":2}`,
			shapeTable("800", "87.6", "160,160,160,160,160", r3,
				[]string{cEmpty, cEmpty, cWide, cMrg, cR1C3},
				[]string{cEmpty, cEmpty, cR2C1, cR2C2, cTall},
				[]string{cEmpty, cEmpty, cEmpty, cNone, cMrg})},
		{"delete the last column of a column span", `{"op":"column.delete","at":"slide1/s3/column:2"}`,
			shapeTable("320", "87.6", "160,160", r3,
				[]string{`{"html":"<p lang=\"en-US\">Wide</p>"}`, cR1C3},
				[]string{cR2C1, cTall},
				[]string{cEmpty, cMrg})},
		{"delete a whole column span", `{"op":"column.delete","at":"slide1/s3/column:1","count":2}`,
			shapeTable("160", "87.6", "160", r3,
				[]string{cR1C3},
				[]string{cTall},
				[]string{cMrg})},
		{"delete the column of a row span", `{"op":"column.delete","at":"slide1/s3/column:3"}`,
			shapeTable("320", "87.6", "160,160", r3,
				[]string{cWide, cMrg},
				[]string{cR2C1, cR2C2},
				[]string{cEmpty, cNone})},
	} {
		t.Run(c.name, func(t *testing.T) {
			path := pptxtest.Deck(t, pptxtest.MergedTableSlide())
			res, err := Run(path, []byte(`{"ops":[`+c.ops+`]}`), Options{})
			if err != nil {
				t.Fatal(err)
			}
			if len(res.Changed) != 1 || string(res.Changed[0]) != c.want {
				t.Errorf("changed %d:\n%s\nwant\n%s", len(res.Changed), res.Changed, c.want)
			}
			if got := tableJSON(t, path, "s3", view.Options{}); got != c.want {
				t.Errorf("read back:\n%s\nwant\n%s", got, c.want)
			}
		})
	}
}

// TestTableShapeUndo: an insert and the delete of what it inserted, in
// one plan, write nothing (the spans and the frame size are restored to
// their stored text), inside and outside merged regions.
func TestTableShapeUndo(t *testing.T) {
	for _, pair := range [][2]string{
		{`{"op":"row.insert","at":"slide1/s3/row:2","position":"after","count":2}`, `{"op":"row.delete","at":"slide1/s3/row:3","count":2}`},
		{`{"op":"row.insert","at":"slide1/s3/row:1","position":"before"}`, `{"op":"row.delete","at":"slide1/s3/row:1"}`},
		{`{"op":"column.insert","at":"slide1/s3/column:1","position":"after"}`, `{"op":"column.delete","at":"slide1/s3/column:2"}`},
		{`{"op":"column.insert","at":"slide1/s3/column:3","position":"after","count":3}`, `{"op":"column.delete","at":"slide1/s3/column:4","count":3}`},
	} {
		path := pptxtest.Deck(t, pptxtest.MergedTableSlide())
		before := fileBytes(t, path)
		res, err := Run(path, []byte(`{"ops":[`+pair[0]+`,`+pair[1]+`]}`), Options{})
		if err != nil {
			t.Fatalf("%s: %v", pair, err)
		}
		if len(res.Parts) != 0 || res.Saved != "" || !bytes.Equal(fileBytes(t, path), before) {
			t.Errorf("%s: wrote %v", pair, res.Parts)
		}
	}
}

// blockSlide is a 3 by 3 table whose row 1 cell 1 spans two rows and two
// columns: (1,2) hMerge, (2,1) vMerge, (2,2) both. Its merged cells do
// not repeat the spans, as those PowerPoint writes do (repeatedSpans).
func blockSlide() []byte {
	tbl := pptxtest.TblPr + pptxtest.Grid(3) +
		pptxtest.Row(pptxtest.Cell(` gridSpan="2" rowSpan="2"`, "Block"), pptxtest.EmptyCell(` hMerge="1"`), pptxtest.Cell("", "r1c3")) +
		pptxtest.Row(pptxtest.EmptyCell(` vMerge="1"`), pptxtest.EmptyCell(` hMerge="1" vMerge="1"`), pptxtest.Cell("", "r2c3")) +
		pptxtest.Row(pptxtest.Cell("", "r3c1"), pptxtest.Cell("", "r3c2"), pptxtest.Cell("", "r3c3"))
	return pptxtest.Slide(pptxtest.Shape(2, "Title"), pptxtest.TableFrame(3, tbl))
}

// flags returns each cell's spans and merge flags of the first table on
// slide1, as "gsNrsNhv" words ("-" for none).
func flags(t *testing.T, path string) [][]string {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	pt, err := p.Part("/ppt/slides/slide1.xml")
	if err != nil {
		t.Fatal(err)
	}
	doc, err := pt.Tree()
	if err != nil {
		t.Fatal(err)
	}
	var out [][]string
	doc.Root().Walk(func(n *tree.Node) bool {
		if out != nil || !derive.Is(n, derive.PML, "graphicFrame") {
			return out == nil
		}
		tbl, _ := derive.TableElem(n)
		g := derive.ReadTable(tbl)
		if g.CellsErr != nil {
			t.Fatal(g.CellsErr)
		}
		for _, row := range g.Cells {
			var r []string
			for _, c := range row {
				s := ""
				if c.GridSpan > 1 {
					s += "gs" + string(rune('0'+c.GridSpan))
				}
				if c.RowSpan > 1 {
					s += "rs" + string(rune('0'+c.RowSpan))
				}
				if c.HMerge {
					s += "h"
				}
				if c.VMerge {
					s += "v"
				}
				if s == "" {
					s = "-"
				}
				r = append(r, s)
			}
			out = append(out, r)
		}
		return false
	})
	return out
}

// TestTableShapeBlockMerge: inserting a row or column strictly inside a
// region merged both ways grows the span along that axis only and merges
// the new cells the way PowerPoint marks a block's covered cells: the
// region's first column (row) vMerge (hMerge) with the region's gridSpan
// (rowSpan), the others both.
func TestTableShapeBlockMerge(t *testing.T) {
	for _, c := range []struct {
		op   string
		want string
	}{
		{`{"op":"row.insert","at":"slide1/s3/row:1","position":"after"}`, "[[gs2rs3 h -] [gs2v hv -] [v hv -] [- - -]]"},
		{`{"op":"column.insert","at":"slide1/s3/column:2","position":"before"}`, "[[gs3rs2 rs2h h -] [v hv hv -] [- - - -]]"},
		{`{"op":"column.insert","at":"slide1/s3/column:3","position":"before"}`, "[[gs2rs2 h - -] [v hv - -] [- - - -]]"},
		{`{"op":"row.delete","at":"slide1/s3/row:2"}`, "[[gs2 h -] [- - -]]"},
		{`{"op":"column.delete","at":"slide1/s3/column:2"}`, "[[rs2 -] [v -] [- -]]"},
	} {
		path := pptxtest.Deck(t, blockSlide())
		if _, err := Run(path, []byte(`{"ops":[`+c.op+`]}`), Options{}); err != nil {
			t.Fatalf("%s: %v", c.op, err)
		}
		if got := fmtRows(flags(t, path)); got != c.want {
			t.Errorf("%s:\n got %s\nwant %s", c.op, got, c.want)
		}
	}
}

// repeatedSpans is a 5 by 5 table with a 3 by 3 block at row 2 cell 2
// that states its spans as PowerPoint and Google Slides do: gridSpan
// again on each row's first merged cell, rowSpan on each column's.
func repeatedSpans() []byte {
	tbl := pptxtest.TblPr + pptxtest.Grid(5)
	for r := range 5 {
		var cells []string
		for c := range 5 {
			attrs := ""
			if r >= 1 && r <= 3 && c >= 1 && c <= 3 {
				if c == 1 {
					attrs += ` gridSpan="3"`
				}
				if r == 1 {
					attrs += ` rowSpan="3"`
				}
				if c > 1 {
					attrs += ` hMerge="1"`
				}
				if r > 1 {
					attrs += ` vMerge="1"`
				}
			}
			cells = append(cells, pptxtest.EmptyCell(attrs))
		}
		tbl += pptxtest.Row(cells...)
	}
	return pptxtest.Slide(pptxtest.Shape(2, "Title"), pptxtest.TableFrame(3, tbl))
}

// TestTableShapeRepeatedSpans: every insert and delete of one or two rows
// or columns of a table whose merged cells repeat the block's spans
// leaves a table that reads back whole, its block written as before, new
// cells included: each first cell of a row (column) repeats the anchor's
// gridSpan (rowSpan); only a delete that cuts the anchor off is refused.
func TestTableShapeRepeatedSpans(t *testing.T) {
	for _, line := range []string{"row", "column"} {
		for at := 1; at <= 5; at++ {
			for count := 1; count <= 2; count++ {
				for _, do := range []string{"before", "after", "delete"} {
					op := fmt.Sprintf(`{"op":"%s.insert","at":"slide1/s3/%[1]s:%d","count":%d,"position":"%s"}`, line, at, count, do)
					along := 3
					switch {
					case do == "delete":
						if at+count > 6 {
							continue
						}
						op = fmt.Sprintf(`{"op":"%s.delete","at":"slide1/s3/%[1]s:%d","count":%d}`, line, at, count)
						for l := at; l < at+count; l++ {
							if l >= 2 && l <= 4 {
								along--
							}
						}
					case at == 3, at == 2 && do == "after", at == 4 && do == "before":
						along += count
					}
					path := pptxtest.Deck(t, repeatedSpans())
					_, err := Run(path, []byte(`{"ops":[`+op+`]}`), Options{})
					if cut := do == "delete" && at <= 2 && at+count > 2; cut {
						if err == nil || !strings.Contains(err.Error(), "cuts a merged cell") {
							t.Errorf("%s: %v, want a refusal", op, err)
						}
						continue
					}
					if err != nil {
						t.Errorf("%s: %v", op, err)
						continue
					}
					want := map[string]int{"row": 3, "column": 3}
					want[line] = along
					gs, rs := "", ""
					if want["column"] > 1 {
						gs = fmt.Sprintf("gs%d", want["column"])
					}
					if want["row"] > 1 {
						rs = fmt.Sprintf("rs%d", want["row"])
					}
					var block [][]string // the block's cells, the rest left out
					for _, row := range flags(t, path) {
						if row = slices.DeleteFunc(row, func(f string) bool { return f == "-" }); len(row) > 0 {
							block = append(block, row)
						}
					}
					var wantBlock [][]string
					for r := range want["row"] {
						var row []string
						for c := range want["column"] {
							switch {
							case r == 0 && c == 0:
								row = append(row, gs+rs)
							case r == 0:
								row = append(row, rs+"h")
							case c == 0:
								row = append(row, gs+"v")
							default:
								row = append(row, "hv")
							}
						}
						wantBlock = append(wantBlock, row)
					}
					if got, want := fmtRows(block), fmtRows(wantBlock); got != want {
						t.Errorf("%s:\n got %s\nwant %s", op, got, want)
					}
				}
			}
		}
	}
}

// fmtRows formats rows of words as [[a b] [c d]].
func fmtRows(rows [][]string) string {
	var r []string
	for _, row := range rows {
		r = append(r, "["+strings.Join(row, " ")+"]")
	}
	return "[" + strings.Join(r, " ") + "]"
}

// TestTableShapeRefusals: deleting the cell that holds a merge while the
// merge reaches past the deleted lines, and deleting every row or
// column, are refused (operation_failed); a line outside the table and
// an object that is not a table are not_found; an unreadable grid is
// unreadable_target; malformed addresses and counts are
// invalid_operation; each writes nothing.
func TestTableShapeRefusals(t *testing.T) {
	unreadable := pptxtest.Slide(pptxtest.TableFrame(3, pptxtest.TblPr+pptxtest.Grid(2)+pptxtest.Row(pptxtest.Cell("", "only one"))))
	for _, c := range []struct {
		slide     []byte
		op        string
		code, msg string
		path      string
	}{
		{nil, `{"op":"row.delete","at":"slide1/s3/row:2"}`, cli.CodeOperationFailed, "row 2 cell 3 spans rows 2 to 3", "ops[0].at"},
		{nil, `{"op":"column.delete","at":"slide1/s3/column:1"}`, cli.CodeOperationFailed, "row 1 cell 1 spans columns 1 to 2", "ops[0].at"},
		{nil, `{"op":"row.delete","at":"slide1/s3/row:1","count":3}`, cli.CodeOperationFailed, "would leave none", "ops[0].at"},
		{nil, `{"op":"column.delete","at":"slide1/s3/column:1","count":3}`, cli.CodeOperationFailed, "would leave none", "ops[0].at"},
		{nil, `{"op":"row.delete","at":"slide1/s3/row:3","count":2}`, cli.CodeNotFound, "reach past the last", "ops[0].at"},
		{nil, `{"op":"row.insert","at":"slide1/s3/row:4","position":"after"}`, cli.CodeNotFound, "there is no row 4", "ops[0].at"},
		{nil, `{"op":"column.insert","at":"slide1/s3/column:4","position":"after"}`, cli.CodeNotFound, "there is no column 4", "ops[0].at"},
		{nil, `{"op":"row.insert","at":"slide1/s2/row:1","position":"after"}`, cli.CodeNotFound, "not a table", "ops[0].at"},
		{nil, `{"op":"row.insert","at":"slide1/s3/row:0","position":"after"}`, cli.CodeInvalidOperation, "count from 1", "ops[0].at"},
		{nil, `{"op":"row.insert","at":"slide1/s3/column:1","position":"after"}`, cli.CodeInvalidOperation, "is not a table row", "ops[0].at"},
		{nil, `{"op":"row.insert","at":"slide1/s3/row:1/cell:1","position":"after"}`, cli.CodeInvalidOperation, "is not a table row", "ops[0].at"},
		{nil, `{"op":"column.delete","at":"slide1/s3/column:1","count":0}`, cli.CodeInvalidOperation, "count is 1 to 1000", "ops[0].count"},
		{nil, `{"op":"row.insert","at":"slide1/s3/row:1"}`, cli.CodeInvalidOperation, "missing field: position", "ops[0].position"},
		{unreadable, `{"op":"row.insert","at":"slide1/s3/row:1","position":"after"}`, cli.CodeUnreadableTarget, "cannot be read", "ops[0].at"},
		{unreadable, `{"op":"column.delete","at":"slide1/s3/column:1"}`, cli.CodeUnreadableTarget, "cannot be read", "ops[0].at"},
	} {
		slide := c.slide
		if slide == nil {
			slide = pptxtest.MergedTableSlide()
		}
		path := pptxtest.Deck(t, slide)
		before := fileBytes(t, path)
		_, err := Run(path, []byte(`{"ops":[`+c.op+`]}`), Options{})
		var ce *cli.Error
		var many cli.Errors
		switch {
		case errors.As(err, &ce):
		case errors.As(err, &many) && len(many) >= 1:
			ce = many[0]
		default:
			t.Errorf("%s: %v, want %s", c.op, err, c.code)
			continue
		}
		text := ce.Message + " " + ce.Detail
		if ce.Code != c.code || !strings.Contains(text, c.msg) || ce.Path != c.path {
			t.Errorf("%s: %s at %s %q, want %s at %s with %q", c.op, ce.Code, ce.Path, text, c.code, c.path, c.msg)
		}
		if !bytes.Equal(fileBytes(t, path), before) {
			t.Errorf("%s: the deck changed", c.op)
		}
	}
}

// idsSlide is a 2 by 2 table with PowerPoint's a16:rowId and a16:colId
// extensions on its rows and grid columns.
func idsSlide() []byte {
	ext := func(uri, local, v string) string {
		return `<a:extLst><a:ext uri="` + uri + `"><a16:` + local + ` xmlns:a16="http://schemas.microsoft.com/office/drawing/2014/main" val="` + v + `"/></a:ext></a:extLst>`
	}
	col := func(v string) string {
		return `<a:gridCol w="2032000">` + ext("{9D8B030D-6E8A-4147-A177-3AD203B41FA5}", "colId", v) + `</a:gridCol>`
	}
	row := func(v, a, b string) string {
		return `<a:tr h="370840">` + pptxtest.Cell("", a) + pptxtest.Cell("", b) + ext("{0D108BD9-81ED-4DB2-BD59-A6C34878D82A}", "rowId", v) + `</a:tr>`
	}
	tbl := pptxtest.TblPr + `<a:tblGrid>` + col("20000") + col("20001") + `</a:tblGrid>` + row("10000", "a", "b") + row("10001", "c", "d")
	return pptxtest.Slide(pptxtest.TableFrame(3, tbl))
}

// lineIDs returns the a16 rowId and colId values of the output, in
// document order.
func lineIDs(t *testing.T, path string) []string {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	pt, err := p.Part("/ppt/slides/slide1.xml")
	if err != nil {
		t.Fatal(err)
	}
	doc, err := pt.Tree()
	if err != nil {
		t.Fatal(err)
	}
	var out []string
	doc.Root().Walk(func(n *tree.Node) bool {
		if derive.Is(n, derive.A16, "rowId") || derive.Is(n, derive.A16, "colId") {
			v, _ := n.Attr("val")
			out = append(out, n.Local()+"="+v)
		}
		return true
	})
	return out
}

// TestTableShapeIDs: a copied row or grid column gets a new a16 id from
// the id source (so a fixed seed gives the same output twice), unique in
// the table, and the originals keep theirs.
func TestTableShapeIDs(t *testing.T) {
	plan := []byte(`{"ops":[{"op":"row.insert","at":"slide1/s3/row:1","position":"after","count":2},{"op":"column.insert","at":"slide1/s3/column:2","position":"after"}]}`)
	clock := time.Date(2000, 1, 1, 0, 0, 0, 0, time.UTC)
	var outs [][]byte
	for range 2 {
		path := pptxtest.Deck(t, idsSlide())
		if _, err := Run(path, plan, Options{IDs: ids.Fixed(7, clock)}); err != nil {
			t.Fatal(err)
		}
		outs = append(outs, fileBytes(t, path))
		got := lineIDs(t, path)
		if len(got) != 7 || got[0] != "colId=20000" || got[1] != "colId=20001" || got[3] != "rowId=10000" || got[6] != "rowId=10001" {
			t.Fatalf("ids %v", got)
		}
		seen := map[string]bool{}
		for _, g := range got {
			if seen[g] {
				t.Errorf("id %s twice: %v", g, got)
			}
			seen[g] = true
		}
	}
	if !bytes.Equal(outs[0], outs[1]) {
		t.Error("a fixed id source gave two outputs")
	}
}

// TestTableShapeManyInserts: a plan of 100 single-line inserts on one
// table (more than the 64 candidates one id key once probed) applies,
// every new row and column gets an id unique in the table, and a fixed
// id source gives the same output twice (hunt3 #2).
func TestTableShapeManyInserts(t *testing.T) {
	for _, op := range []string{
		`{"op":"row.insert","at":"slide1/s3/row:1","position":"after"}`,
		`{"op":"column.insert","at":"slide1/s3/column:1","position":"after"}`,
	} {
		ops := strings.Repeat(op+",", 99) + op
		clock := time.Date(2000, 1, 1, 0, 0, 0, 0, time.UTC)
		var outs [][]byte
		for range 2 {
			path := pptxtest.Deck(t, idsSlide())
			if _, err := Run(path, []byte(`{"ops":[`+ops+`]}`), Options{IDs: ids.Fixed(7, clock)}); err != nil {
				t.Fatalf("%s: %v", op, err)
			}
			outs = append(outs, fileBytes(t, path))
			got := lineIDs(t, path)
			if len(got) != 104 {
				t.Fatalf("%s: %d ids, want 104", op, len(got))
			}
			seen := map[string]bool{}
			for _, g := range got {
				if seen[g] {
					t.Errorf("%s: id %s twice", op, g)
				}
				seen[g] = true
			}
		}
		if !bytes.Equal(outs[0], outs[1]) {
			t.Errorf("%s: a fixed id source gave two outputs", op)
		}
	}
}

// TestTableShapeSmallFrame: on a frame smaller than its grid (as Google
// Slides writes: here 72 by 29.2 pt over a 480 by 87.6 pt grid),
// deleting lines whose size exceeds the frame's applies and leaves the
// frame the size of the remaining lines; a delete the frame can absorb
// still shrinks it by the deleted lines' size, so an insert and its
// delete stay a no-op (hunt3 #3).
func TestTableShapeSmallFrame(t *testing.T) {
	small := bytes.Replace(pptxtest.TableSlide(3, 3), []byte(`cx="6096000" cy="1112520"`), []byte(`cx="914400" cy="370840"`), 1)
	for _, c := range []struct{ op, box string }{
		{`{"op":"row.delete","at":"slide1/s3/row:2","count":2}`, `"box":[72,108,72,29.2]`},
		{`{"op":"column.delete","at":"slide1/s3/column:1","count":2}`, `"box":[72,108,160,29.2]`},
		{`{"op":"row.delete","at":"slide1/s3/row:1"}`, `"box":[72,108,72,0]`},
	} {
		path := pptxtest.Deck(t, small)
		res, err := Run(path, []byte(`{"ops":[`+c.op+`]}`), Options{})
		if err != nil {
			t.Errorf("%s: %v", c.op, err)
			continue
		}
		if len(res.Changed) != 1 || !strings.Contains(string(res.Changed[0]), c.box) {
			t.Errorf("%s: changed %s, want %s", c.op, res.Changed, c.box)
		}
	}
	path := pptxtest.Deck(t, small)
	before := fileBytes(t, path)
	if _, err := Run(path, []byte(`{"ops":[{"op":"row.insert","at":"slide1/s3/row:1","position":"after","count":3},{"op":"row.delete","at":"slide1/s3/row:2","count":3}]}`), Options{}); err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(fileBytes(t, path), before) {
		t.Error("insert and delete on a small frame wrote the deck")
	}
}

// TestTableShapeSizeRange: a stored column width outside what the schema
// allows (ST_Coordinate) makes the column operations unreadable_target
// at at, while read and the row operations still work; a frame an
// insert would make larger than ST_PositiveCoordinate is refused at at,
// in the plan's units, with nothing written (hunt3 #4).
func TestTableShapeSizeRange(t *testing.T) {
	table := func(w, cx string) []byte {
		s := strings.ReplaceAll(string(pptxtest.TableSlide(2, 2)), `w="2032000"`, `w="`+w+`"`)
		return []byte(strings.Replace(s, `cx="6096000"`, `cx="`+cx+`"`, 1))
	}
	huge := table("9223372036854775807", "6096000")
	widest := table("27273042316900", "27273042316900")
	for _, c := range []struct {
		slide           []byte
		plan            string
		code, path, msg string
	}{
		{huge, `{"ops":[{"op":"column.insert","at":"slide1/s3/column:1","position":"after","count":2}]}`, cli.CodeUnreadableTarget, "ops[0].at", "column 1's width"},
		{huge, `{"ops":[{"op":"column.delete","at":"slide1/s3/column:1"}]}`, cli.CodeUnreadableTarget, "ops[0].at", "column 1's width"},
		{widest, `{"ops":[{"op":"column.insert","at":"slide1/s3/column:1","position":"after"}]}`, cli.CodeOperationFailed, "ops[0].at", "the table's width would be 4294967294 pt"},
		{widest, `{"units":"emu","ops":[{"op":"column.insert","at":"slide1/s3/column:1","position":"after"}]}`, cli.CodeOperationFailed, "ops[0].at", "the table's width would be 54546084633800 EMU"},
	} {
		path := pptxtest.Deck(t, c.slide)
		before := fileBytes(t, path)
		_, err := Run(path, []byte(c.plan), Options{})
		var ce *cli.Error
		if !lawRefusal(err, &ce) {
			t.Errorf("%s: %v, want %s", c.plan, err, c.code)
			continue
		}
		text := ce.Message + " " + ce.Detail
		if ce.Code != c.code || ce.Path != c.path || !strings.Contains(text, c.msg) || strings.Contains(text, "-9223") || strings.Contains(text, "#") {
			t.Errorf("%s: %s at %s %q, want %s at %s with %q", c.plan, ce.Code, ce.Path, text, c.code, c.path, c.msg)
		}
		if !bytes.Equal(fileBytes(t, path), before) {
			t.Errorf("%s: the deck changed", c.plan)
		}
	}
	// The defect blocks neither read nor the other axis.
	path := pptxtest.Deck(t, huge)
	if _, err := readSlide(path, "slide1"); err != nil {
		t.Fatal(err)
	}
	if _, err := Run(path, []byte(`{"ops":[{"op":"row.insert","at":"slide1/s3/row:1","position":"after"}]}`), Options{}); err != nil {
		t.Errorf("row.insert beside a defective column: %v", err)
	}
}

// TestTableShapeMessages: the row and column refusals name what is
// wrong in the plan's terms: the path is the field (ops[0].at), the
// message has no edit-layer prefix or internal address (slide1#3, a
// bare s3), and a line number with a leading zero is refused as
// malformed, as the docx grammar refuses one (hunt3 #11).
func TestTableShapeMessages(t *testing.T) {
	unreadable := pptxtest.Slide(pptxtest.TableFrame(3, pptxtest.TblPr+pptxtest.Grid(2)+pptxtest.Row(pptxtest.Cell("", "only one"))))
	for _, c := range []struct {
		slide           []byte
		op              string
		code, path, msg string
	}{
		{nil, `{"op":"row.delete","at":"slide1/s3/row:2"}`, cli.CodeOperationFailed, "ops[0].at", "the change cuts a merged cell: row 2 cell 3 spans rows 2 to 3"},
		{nil, `{"op":"column.delete","at":"slide1/s3/column:1","count":3}`, cli.CodeOperationFailed, "ops[0].at", "deleting 3 of the 3 columns of the table would leave none"},
		{nil, `{"op":"row.insert","at":"slide1/s3/row:4","position":"after"}`, cli.CodeNotFound, "ops[0].at", "slide1/s3/row:4 names nothing in the deck: the table has 3 rows; there is no row 4"},
		{nil, `{"op":"row.insert","at":"slide1/s2/row:1","position":"after"}`, cli.CodeNotFound, "ops[0].at", "slide1/s2/row:1 names nothing in the deck: the object is not a table"},
		{unreadable, `{"op":"row.insert","at":"slide1/s3/row:1","position":"after"}`, cli.CodeUnreadableTarget, "ops[0].at", "slide1/s3/row:1: the table cannot be read: table grid is inconsistent"},
		{nil, `{"op":"row.insert","at":"slide1/s3/row:01","position":"after"}`, cli.CodeInvalidOperation, "ops[0].at", "no leading zero"},
		{nil, `{"op":"column.delete","at":"slide1/s3/column:02"}`, cli.CodeInvalidOperation, "ops[0].at", "no leading zero"},
		{nil, `{"op":"text.set","at":"slide1/s3/row:01/cell:1","html":"<p>x</p>"}`, cli.CodeInvalidOperation, "ops[0].at", "no leading zero"},
	} {
		slide := c.slide
		if slide == nil {
			slide = pptxtest.MergedTableSlide()
		}
		path := pptxtest.Deck(t, slide)
		_, err := Run(path, []byte(`{"ops":[`+c.op+`]}`), Options{})
		var ce *cli.Error
		if !lawRefusal(err, &ce) {
			t.Errorf("%s: %v, want %s", c.op, err, c.code)
			continue
		}
		text := ce.Message + " " + ce.Detail
		if ce.Code != c.code || ce.Path != c.path || !strings.Contains(text, c.msg) ||
			strings.Contains(text, "edit:") || strings.Contains(text, "#") || strings.Contains(text, " s3 ") || strings.Contains(text, "EMU") {
			t.Errorf("%s: %s at %s %q, want %s at %s with %q", c.op, ce.Code, ce.Path, text, c.code, c.path, c.msg)
		}
	}
}
