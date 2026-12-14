package ops_test

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// FuzzFreezeViews: on any sheetViews text and cell, FreezeViews never
// panics; on well-formed input its output is well-formed, freezing it
// again changes nothing, ViewsHead reads it as ReadHead does, and the
// first view reads back as the cell (unfrozen for A1).
func FuzzFreezeViews(f *testing.F) {
	for _, v := range []string{emsi, general, plain, "", `<sheetViews><sheetView topLeftCell="C10" workbookViewId="0"><pane ySplit="1" topLeftCell="C11" state="frozen"/></sheetView></sheetViews>`} {
		f.Add(v, 2, 2)
		f.Add(v, 1, 1)
	}
	const ns = ` xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"`
	f.Fuzz(func(t *testing.T, views string, row, col int) {
		if row < 1 || col < 1 || row > formula.MaxRows || col > formula.MaxCols {
			return
		}
		cell := formula.Cell{Row: row, Col: col}
		out, err := ops.FreezeViews(views, "", cell)
		if err != nil || tree.Check([]byte("<worksheet"+ns+">"+views+"</worksheet>")) != nil {
			return
		}
		if tree.Check([]byte("<worksheet"+ns+">"+out+"</worksheet>")) != nil {
			t.Fatalf("not well-formed: %q", out)
		}
		again, err := ops.FreezeViews(out, "", cell)
		if err != nil || again != out {
			t.Fatalf("not idempotent: %q then %q (%v)", out, again, err)
		}
		h, err := sheet.ReadHead("<worksheet" + ns + ">" + out + "</worksheet>")
		if err != nil || !h.View {
			return
		}
		if v, err := ops.ViewsHead(out); err != nil || v != h {
			t.Fatalf("ViewsHead %+v (%v), ReadHead %+v of %q", v, err, h, out)
		}
		got, frozen, ok := sheet.Freeze(h)
		unfreeze := row == 1 && col == 1
		if !ok || frozen == unfreeze || frozen && (got.Row != row || got.Col != col) {
			t.Fatalf("%q at %v reads back %v frozen %v ok %v", out, cell, got, frozen, ok)
		}
	})
}
