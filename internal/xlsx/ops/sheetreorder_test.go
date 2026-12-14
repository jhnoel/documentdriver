package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestSpanMoved: which moves change what a 3-D span covers.
func TestSpanMoved(t *testing.T) {
	order := []string{"Jan", "Feb", "Mar", "Sum"}
	for _, c := range []struct {
		text  string
		after []string
		want  bool
	}{
		{"SUM(Jan:Mar!B2)", []string{"Jan", "Feb", "Mar", "Sum"}, false},
		{"SUM(Jan:Mar!B2)", []string{"Feb", "Jan", "Mar", "Sum"}, true},  // Feb out
		{"SUM(Jan:Mar!B2)", []string{"Jan", "Mar", "Feb", "Sum"}, true},  // Feb out
		{"SUM(Jan:Mar!B2)", []string{"Jan", "Feb", "Sum", "Mar"}, true},  // Sum in
		{"SUM(Jan:Mar!B2)", []string{"Sum", "Jan", "Feb", "Mar"}, false}, // outside moves
		{"SUM(Jan:Mar!B2)", []string{"Mar", "Feb", "Jan", "Sum"}, false}, // ends swap, same sheets
		{"SUM('jan:mar'!B2)", []string{"Feb", "Jan", "Mar", "Sum"}, true},
		{"SUM(Jan!B2:Mar!B2)", []string{"Feb", "Jan", "Mar", "Sum"}, false}, // two refs, no span
		{"SUM([1]Jan:Mar!B2)", []string{"Feb", "Jan", "Mar", "Sum"}, false}, // another workbook
		{"SUM(Jan:Apr!B2)", []string{"Feb", "Jan", "Mar", "Sum"}, false},    // no such sheet
		{`"Jan:Mar!B2"`, []string{"Feb", "Jan", "Mar", "Sum"}, false},       // a string
	} {
		if got := ops.SpanMoved(c.text, order, c.after); got != c.want {
			t.Errorf("%s after %v: %v, want %v", c.text, c.after, got, c.want)
		}
	}
}

// TestSheetReorder: the tab order, what names a sheet by index, 3-D
// spans and refusals.
func TestSheetReorder(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{
			ActiveTab:    2,
			DefinedNames: `<definedName name="L" localSheetId="0">Jan!$A$1</definedName><definedName name="M" localSheetId="2">Mar!$A$1</definedName><definedName name="Bad" localSheetId="9">1</definedName>`,
			Sheets: []xlsxtest.Sheet{
				{Name: "Jan", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
				{Name: "Feb", Rows: `<row r="1"><c r="A1"><v>2</v></c></row>`},
				{Name: "Mar", Rows: `<row r="1"><c r="A1"><v>3</v></c></row>`},
				{Name: "Sum", Rows: `<row r="1"><c r="A1"><f>SUM(Jan:Mar!A1)</f><v>6</v></c></row>`},
			},
		}
		// Mar to the front: Mar Jan Feb Sum. Jan:Mar now spans
		// positions 0 and 1, so Feb leaves it.
		r := runOps(t, b, &ops.SheetReorder{At: ops.AtSheet("sheet:Mar"), To: ops.AtSheet("sheet:Jan"), Position: ops.Before}).ok()
		if got := strings.Join(r.ws.Order(), ","); got != "Mar,Jan,Feb,Sum" {
			t.Errorf("order %s", got)
		}
		wb, _ := r.ws.WorkbookTree()
		s := string(wb.Bytes())
		for _, want := range []string{`name="L" localSheetId="1"`, `name="M" localSheetId="0"`, `name="Bad" localSheetId="9"`} {
			if !strings.Contains(s, want) {
				t.Errorf("workbook lacks %s: %s", want, s)
			}
		}
		if strings.Contains(s, "activeTab") { // Mar, now 0: unwritten
			t.Errorf("workbook: %s", s)
		}
		if !r.ws.RecalcRequested() {
			t.Error("a span that lost Feb did not ask for recalculation")
		}
		// Sum to the front: no span changes, the active Mar moves to 3.
		r = runOps(t, b, &ops.SheetReorder{At: ops.AtSheet("sheet:Sum"), To: ops.AtSheet("sheet:Jan"), Position: ops.Before}).ok()
		if r.ws.RecalcRequested() {
			t.Error("a move outside every span asked for recalculation")
		}
		wb, _ = r.ws.WorkbookTree()
		if s := string(wb.Bytes()); !strings.Contains(s, `activeTab="3"`) || !strings.Contains(s, `name="L" localSheetId="1"`) {
			t.Errorf("workbook: %s", s)
		}
		// Where it is already: nothing changes.
		r = runOps(t, b, &ops.SheetReorder{At: ops.AtSheet("sheet:Feb"), To: ops.AtSheet("sheet:Jan"), Position: ops.After}).ok()
		if len(r.env[0].Changed) != 0 {
			t.Errorf("a move in place changed %+v", r.env[0].Changed)
		}
		// The first sheet moves and no activeTab is stored: it is written.
		two := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "A"}, {Name: "B"}}}
		r = runOps(t, two, &ops.SheetReorder{At: ops.AtSheet("sheet:A"), To: ops.AtSheet("sheet:B"), Position: ops.After}).ok()
		wb, _ = r.ws.WorkbookTree()
		if s := string(wb.Bytes()); !strings.Contains(s, `activeTab="1"`) {
			t.Errorf("workbook: %s", s)
		}
		runOps(t, b, &ops.SheetReorder{At: ops.AtSheet("sheet:Jan"), To: ops.AtSheet("sheet:jan"), Position: ops.After}).refused(0, cli.CodeOperationFailed, "to")
		runOps(t, b, &ops.SheetReorder{At: ops.AtSheet("sheet:Nope"), To: ops.AtSheet("sheet:Jan"), Position: ops.After}).refused(0, cli.CodeNotFound, "at")
		runOps(t, b, &ops.SheetReorder{At: ops.AtSheet("sheet:Jan"), To: ops.AtSheet("sheet:Nope"), Position: ops.After}).refused(0, cli.CodeNotFound, "to")
	})
}
