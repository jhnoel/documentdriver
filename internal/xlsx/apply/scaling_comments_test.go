package apply

import (
	"os"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// noteBook is a sheet of rows rows (xlsxtest.Grid) with a note on
// column A of every row: the comments part and the VML drawing hold one
// comment and one shape per row, the drawing's id blocks ("1,2,...", as
// Excel lists several) enough for them all and one more.
func noteBook(t testing.TB, rows int) string {
	t.Helper()
	var list, shapes strings.Builder
	var blocks []string
	for b := 1; b <= rows/1024+1; b++ {
		blocks = append(blocks, strconv.Itoa(b))
	}
	for r := 1; r <= rows; r++ {
		n := strconv.Itoa(r)
		list.WriteString(`<comment ref="A` + n + `" authorId="0"><text><t>note ` + n + `</t></text></comment>`)
		shapes.WriteString(cmNote(strconv.Itoa(1024+r), strconv.Itoa(r-1), "0"))
	}
	b := xlsxtest.Book{SST: []string{"<t>x</t>"}, Sheets: []xlsxtest.Sheet{{Name: "Budget", Rows: xlsxtest.Grid(rows, 10), End: `<legacyDrawing r:id="rIdV1"/>`,
		Rels: []string{
			`<Relationship Id="rIdC1" Type="` + ctypes.RelComments + `" Target="../comments1.xml"/>`,
			`<Relationship Id="rIdV1" Type="` + ctypes.RelVmlDrawing + `" Target="../drawings/vmlDrawing1.vml"/>`,
		}}},
		Parts: []xlsxtest.Part{
			{Name: "xl/comments1.xml", ContentType: ctypes.CTSpreadsheetmlComments, Body: `<comments xmlns="` + xlsxtest.NSMain + `"><authors><author>Ada</author></authors><commentList>` + list.String() + `</commentList></comments>`},
			{Name: "xl/drawings/vmlDrawing1.vml", ContentType: ctypes.CTVmlDrawing, Body: cmVML(strings.Join(blocks, ","), shapes.String())},
		}}
	p, err := b.Write(t.TempDir(), "notes.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// TestScalingComments: comment.add, comment.set and comment.delete,
// and read --kind comments, are linear in the sheet and its notes (a
// unit is a row with a note).
func TestScalingComments(t *testing.T) {
	xlsxtest.Skip(t, func() {
		laws.Scales(t, "xlsx apply comment.add, many notes", func(n int) (func() error, error) {
			in := noteBook(t, n)
			p := ops.NewPlan(&ops.CommentAdd{At: ops.AtCell("Budget!B2"), Text: "new", Author: "Bob"})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply comment.set, many notes", func(n int) (func() error, error) {
			in := noteBook(t, n)
			p := ops.NewPlan(&ops.CommentSet{At: ops.AtCell("Budget!A2"), Text: "changed"})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply comment.delete, many notes", func(n int) (func() error, error) {
			in := noteBook(t, n)
			p := ops.NewPlan(&ops.CommentDelete{At: ops.AtCell("Budget!A2")})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx read --kind comments, many notes", func(n int) (func() error, error) {
			data, err := os.ReadFile(noteBook(t, n)) //nolint:gosec // test input
			if err != nil {
				return nil, err
			}
			return func() error { _, err := read.Comments(data, "", read.Options{}); return err }, nil
		})
	})
}
