package apply

import (
	"bytes"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
)

// eqCell returns an a:tc whose one paragraph holds text and then n
// equations (lawEqInline, from pandoc's equations.pptx), declaring a14
// on the cell.
func eqCell(text string, n int) string {
	return `<a:tc xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><a:txBody><a:bodyPr/><a:lstStyle/><a:p>` +
		`<a:r><a:rPr lang="en-US"/><a:t>` + text + `</a:t></a:r>` + strings.Repeat(lawEqInline, n) +
		`</a:p></a:txBody><a:tcPr/></a:tc>`
}

// eqTableSlide is a 4 by 3 table frame s3 whose cells hold equations:
// row 1 cell 2 one, row 2 cell 1 one, row 3 cell 1 two and row 3 cell 2
// one; row 4 holds none.
func eqTableSlide() []byte {
	tbl := pptxtest.TblPr + pptxtest.Grid(3) +
		pptxtest.Row(pptxtest.Cell("", "a"), eqCell("b", 1), pptxtest.Cell("", "c")) +
		pptxtest.Row(eqCell("d", 1), pptxtest.Cell("", "e"), pptxtest.Cell("", "f")) +
		pptxtest.Row(eqCell("g", 2), eqCell("h", 1), pptxtest.Cell("", "i")) +
		pptxtest.Row(pptxtest.Cell("", "j"), pptxtest.Cell("", "k"), pptxtest.Cell("", "l"))
	return pptxtest.Slide(pptxtest.Shape(2, "Title"), pptxtest.TableFrame(3, tbl))
}

// reCellEqRef finds the equation addresses of table s3 in read's JSON
// (data-ref values, with the JSON escape of their quotes).
var reCellEqRef = regexp.MustCompile(`slide1/s3/row:[0-9]+/cell:[0-9]+/equation:[0-9]+`)

// cellEqRefs returns the equation addresses read shows for table s3 of
// path.
func cellEqRefs(t *testing.T, path string) []string {
	t.Helper()
	return reCellEqRef.FindAllString(tableJSON(t, path, "s3", view.Options{}), -1)
}

// TestTableEquationsDeleted: row.delete and column.delete list in
// deleted every equation of the cells they delete, addressed as read
// showed them in the input, each once; equations in cells a delete only
// shifts are followed, not listed; the table is in changed.
func TestTableEquationsDeleted(t *testing.T) {
	const (
		e12  = "slide1/s3/row:1/cell:2/equation:1"
		e21  = "slide1/s3/row:2/cell:1/equation:1"
		e31a = "slide1/s3/row:3/cell:1/equation:1"
		e31b = "slide1/s3/row:3/cell:1/equation:2"
		e32  = "slide1/s3/row:3/cell:2/equation:1"
	)
	eq := func(at string) string {
		return `<opaque data-ref=\"` + at + `\" data-kind=\"equation\"></opaque>`
	}
	for _, c := range []struct {
		name, ops string
		want      []string
		noop      bool
	}{
		{"a row holding one equation", `{"op":"row.delete","at":"slide1/s3/row:2"}`, []string{e21}, false},
		{"a column holding two", `{"op":"column.delete","at":"slide1/s3/column:2"}`, []string{e12, e32}, false},
		{"a row holding none", `{"op":"row.delete","at":"slide1/s3/row:4"}`, []string{}, false},
		{"two columns", `{"op":"column.delete","at":"slide1/s3/column:1","count":2}`, []string{e12, e21, e31a, e31b, e32}, false},
		{"a row an insert shifted", `{"op":"row.insert","at":"slide1/s3/row:2","position":"before"},{"op":"row.delete","at":"slide1/s3/row:3"}`, []string{e21}, false},
		{"a column a delete shifted", `{"op":"column.delete","at":"slide1/s3/column:1"},{"op":"column.delete","at":"slide1/s3/column:1"}`, []string{e12, e21, e31a, e31b, e32}, false},
		{"insert and delete it again", `{"op":"row.insert","at":"slide1/s3/row:2","position":"before"},{"op":"row.delete","at":"slide1/s3/row:2"}`, []string{}, true},
		{"text.set deletes one, then its row goes", `{"op":"text.set","at":"slide1/s3/row:3/cell:1","html":"<p>g` + eq(e31b) + `</p>","delete":["` + e31a + `"]},{"op":"row.delete","at":"slide1/s3/row:3"}`, []string{e31a, e31b, e32}, false},
		{"text.set in a shifted row", `{"op":"row.delete","at":"slide1/s3/row:1"},{"op":"text.set","at":"slide1/s3/row:2/cell:1","html":"<p>g` + eq("slide1/s3/row:2/cell:1/equation:2") + `</p>","delete":["slide1/s3/row:2/cell:1/equation:1"]}`, []string{e31a, e12}, false},
	} {
		t.Run(c.name, func(t *testing.T) {
			path := pptxtest.Deck(t, eqTableSlide())
			before := fileBytes(t, path)
			if got := cellEqRefs(t, path); !slices.Equal(got, []string{e12, e21, e31a, e31b, e32}) {
				t.Fatalf("fixture reads equations %q", got)
			}
			res, err := Run(path, []byte(`{"ops":[`+c.ops+`]}`), Options{})
			if err != nil {
				t.Fatal(err)
			}
			if !slices.Equal(res.Deleted, c.want) {
				t.Errorf("deleted %q, want %q", res.Deleted, c.want)
			}
			if c.noop {
				if len(res.Parts) != 0 || !bytes.Equal(fileBytes(t, path), before) {
					t.Errorf("wrote %v", res.Parts)
				}
				return
			}
			if len(res.Changed) != 1 || !strings.Contains(string(res.Changed[0]), `"id":"slide1/s3"`) {
				t.Errorf("changed %s, want the table", res.Changed)
			}
		})
	}
}
