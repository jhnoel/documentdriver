package apply

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// linkBook is a sheet of rows rows (xlsxtest.Grid) with a URL hyperlink
// on column A of every row, each with a relationship of its own.
func linkBook(t testing.TB, rows int) string {
	t.Helper()
	var links strings.Builder
	links.WriteString("<hyperlinks>")
	rels := make([]string, 0, rows)
	for r := 1; r <= rows; r++ {
		n := strconv.Itoa(r)
		links.WriteString(`<hyperlink ref="A` + n + `" r:id="rIdH` + n + `"/>`)
		rels = append(rels, `<Relationship Id="rIdH`+n+`" Type="`+ctypes.RelHyperlink+`" Target="https://example.com/`+n+`" TargetMode="External"/>`)
	}
	links.WriteString("</hyperlinks>")
	p, err := xlsxtest.Book{SST: []string{"<t>x</t>"}, Sheets: []xlsxtest.Sheet{{Name: "Budget", Rows: xlsxtest.Grid(rows, 10), Tail: links.String(), Rels: rels}}}.Write(t.TempDir(), "links.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// TestScalingHyperlinks: range.set_hyperlink replacing one link and
// range.delete_hyperlink removing every link (and relationship) are
// linear in the sheet and its links (units of 25 rows, each with a
// link).
func TestScalingHyperlinks(t *testing.T) {
	xlsxtest.Skip(t, func() {
		laws.Scales(t, "xlsx apply range.set_hyperlink, many links", func(n int) (func() error, error) {
			in := linkBook(t, n*25)
			p := ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange("Budget!A2"), URL: ops.Ptr("https://example.com/new"), Tooltip: ops.Ptr("t")})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply range.delete_hyperlink, every link", func(n int) (func() error, error) {
			in := linkBook(t, n*25)
			p := ops.NewPlan(&ops.RangeDeleteHyperlink{At: ops.AtRange(model.Area("Budget", 1, 1, n*25, 10))})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
	})
}
