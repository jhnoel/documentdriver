package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// The sheetViews below are copied from corpus files Excel wrote:
// emsi from calamine tests/EMSI_JobChange_UK.xlsx, general from
// apache-poi test-data/spreadsheet/GeneralFormatTests.xlsx.
const (
	emsi    = `<sheetViews><sheetView showGridLines="0" tabSelected="1" workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/><selection pane="bottomLeft" activeCell="A2" sqref="A2"/></sheetView></sheetViews>`
	general = `<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/><selection sqref="A1:XFD1"/><selection pane="bottomLeft" activeCell="C69" sqref="C69"/></sheetView></sheetViews>`
	plain   = `<sheetViews><sheetView workbookViewId="0"/></sheetViews>`
)

// TestFreezeViews: the kernel's rows.
func TestFreezeViews(t *testing.T) {
	for _, c := range []struct{ name, views, prefix, cell, want string }{
		{"freeze both", plain, "", "B2",
			`<sheetViews><sheetView workbookViewId="0"><pane xSplit="1" ySplit="1" topLeftCell="B2" activePane="bottomRight" state="frozen"/></sheetView></sheetViews>`},
		{"top row, Excel's form", plain, "", "A2",
			`<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>`},
		{"unfreeze drops the pane's selection", emsi, "", "A1",
			`<sheetViews><sheetView showGridLines="0" tabSelected="1" workbookViewId="0"/></sheetViews>`},
		{"columns only", emsi, "", "C1",
			`<sheetViews><sheetView showGridLines="0" tabSelected="1" workbookViewId="0"><pane xSplit="2" topLeftCell="C1" activePane="topRight" state="frozen"/></sheetView></sheetViews>`},
		{"refreeze keeps selections of remaining panes", general, "", "C3",
			`<sheetViews><sheetView workbookViewId="0"><pane xSplit="2" ySplit="2" topLeftCell="C3" activePane="bottomRight" state="frozen"/><selection sqref="A1:XFD1"/><selection pane="bottomLeft" activeCell="C69" sqref="C69"/></sheetView></sheetViews>`},
		{"scrolled view starts at A1", `<sheetViews><sheetView topLeftCell="C10" workbookViewId="0"></sheetView></sheetViews>`, "", "B2",
			`<sheetViews><sheetView workbookViewId="0"><pane xSplit="1" ySplit="1" topLeftCell="B2" activePane="bottomRight" state="frozen"/></sheetView></sheetViews>`},
		{"unfreeze keeps the scroll", `<sheetViews><sheetView topLeftCell="C10" workbookViewId="0"><pane ySplit="1" topLeftCell="C11" state="frozen"/></sheetView></sheetViews>`, "", "A1",
			`<sheetViews><sheetView topLeftCell="C10" workbookViewId="0"/></sheetViews>`},
		{"every view", `<sheetViews><sheetView workbookViewId="0"/><sheetView workbookViewId="1"/></sheetViews>`, "", "A2",
			`<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView><sheetView workbookViewId="1"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>`},
		{"no views, unfrozen", "", "", "A1", ""},
		{"no views, prefixed", "", "x:", "A2",
			`<x:sheetViews><x:sheetView workbookViewId="0"><x:pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></x:sheetView></x:sheetViews>`},
		{"already unfrozen", plain, "", "A1", plain},
	} {
		t.Run(c.name, func(t *testing.T) {
			cell, ok := formula.ParseCell(c.cell)
			if !ok {
				t.Fatal(c.cell)
			}
			got, err := ops.FreezeViews(c.views, c.prefix, cell)
			if err != nil {
				t.Fatal(err)
			}
			if got != c.want {
				t.Errorf("got  %s\nwant %s", got, c.want)
			}
		})
	}
}

// TestSelectViews: tabSelected on and off, any true spelling kept.
func TestSelectViews(t *testing.T) {
	for _, c := range []struct {
		views string
		on    bool
		want  string
	}{
		{emsi, false, strings.Replace(emsi, ` tabSelected="1"`, "", 1)},
		{emsi, true, emsi},
		{plain, true, `<sheetViews><sheetView workbookViewId="0" tabSelected="1"/></sheetViews>`},
		{`<sheetViews><sheetView tabSelected="true" workbookViewId="0"/></sheetViews>`, true, `<sheetViews><sheetView tabSelected="true" workbookViewId="0"/></sheetViews>`},
		{plain, false, plain},
		{"", true, ""},
	} {
		got, err := ops.SelectViews(c.views, c.on)
		if err != nil || got != c.want {
			t.Errorf("%s %v:\n got %s %v\nwant %s", c.views, c.on, got, err, c.want)
		}
	}
}

// TestSheetSet: states, the active tab, freezes read back, refusals.
func TestSheetSet(t *testing.T) {
	xlsxtest.Skip(t, func() {
		three := xlsxtest.Book{ActiveTab: 1, Sheets: []xlsxtest.Sheet{
			{Name: "A"},
			{Name: "B", Views: `<sheetViews><sheetView tabSelected="1" workbookViewId="0"/></sheetViews>`},
			{Name: "C", State: "hidden"},
		}}
		// Hiding the active sheet B: C is hidden, so A becomes active.
		r := runOps(t, three, &ops.SheetSet{At: ops.AtSheet("sheet:B"), State: ops.Ptr("hidden")}).ok()
		wb, _ := r.ws.WorkbookTree()
		if s := string(wb.Bytes()); strings.Contains(s, `activeTab`) { // 0, unwritten
			t.Errorf("workbook: %s", s)
		}
		if s := r.sheet(2); strings.Contains(s, "tabSelected") {
			t.Errorf("B still selected: %s", s)
		}
		if s := r.sheet(1); !strings.Contains(s, `tabSelected="1"`) {
			t.Errorf("A not selected: %s", s)
		}
		// Showing C and hiding B: C, to B's right, becomes active.
		r = runOps(t, three,
			&ops.SheetSet{At: ops.AtSheet("sheet:C"), State: ops.Ptr("visible")},
			&ops.SheetSet{At: ops.AtSheet("sheet:B"), State: ops.Ptr("very_hidden")}).ok()
		wb, _ = r.ws.WorkbookTree()
		if s := string(wb.Bytes()); !strings.Contains(s, `activeTab="2"`) || !strings.Contains(s, `state="veryHidden"`) || strings.Contains(s, `state="hidden"`) {
			t.Errorf("workbook: %s", s)
		}
		// The last visible sheet stays.
		runOps(t, three,
			&ops.SheetSet{At: ops.AtSheet("sheet:A"), State: ops.Ptr("hidden")},
			&ops.SheetSet{At: ops.AtSheet("sheet:B"), State: ops.Ptr("hidden")}).refused(1, cli.CodeOperationFailed, "state")
		runOps(t, three, &ops.SheetSet{At: ops.AtSheet("sheet:Nope"), State: ops.Ptr("hidden")}).refused(0, cli.CodeNotFound, "at")

		// A freeze reads back as the cell given, through an alias.
		r = runOps(t, book(""),
			&ops.SheetAdd{Name: "New", As: ops.Ptr("n")},
			&ops.SheetSet{At: ops.AtSheet("$n"), Freeze: ops.Ptr("C5")}).ok()
		res, err := read.Workbook(r.sealed(), read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		if got := res.Sheets[len(res.Sheets)-1]; got.Name != "New" || got.Freeze != "C5" {
			t.Errorf("summary %+v", got)
		}
	})
}

// TestSheetSetReadsExcelFreezes: the summary derives freezes from the
// split counts, not the bottom pane's scroll position (apache-poi
// NumberFormatApproxTests.xlsx: ySplit 1, pane scrolled to A173), and a
// prefixed worksheet's freeze is read and rewritten.
func TestSheetSetReadsExcelFreezes(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
			{Name: "S", Views: `<sheetViews><sheetView tabSelected="1" workbookViewId="0"><pane ySplit="1" topLeftCell="A173" activePane="bottomLeft" state="frozen"/><selection sqref="A1:XFD1"/><selection pane="bottomLeft" activeCell="A250" sqref="A250"/></sheetView></sheetViews>`},
			{Name: "P", Prefix: "x", Views: `<x:sheetViews><x:sheetView workbookViewId="0"/></x:sheetViews>`},
			{Name: "Split", Views: `<sheetViews><sheetView workbookViewId="0"><pane xSplit="2000" ySplit="600" topLeftCell="D5"/></sheetView></sheetViews>`},
		}}
		r := runOps(t, b,
			&ops.SheetSet{At: ops.AtSheet("sheet:S"), Freeze: ops.Ptr("A2")}, // already: no-op
			&ops.SheetSet{At: ops.AtSheet("sheet:P"), Freeze: ops.Ptr("B1")}).ok()
		if len(r.env[0].Changed) != 0 {
			t.Errorf("a freeze the sheet has changed %+v", r.env[0].Changed)
		}
		res, err := read.Workbook(r.sealed(), read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		var got []string
		for _, s := range res.Sheets {
			got = append(got, s.Name+":"+s.Freeze)
		}
		if strings.Join(got, ",") != "S:A2,P:B1,Split:" {
			t.Errorf("freezes %v", got)
		}
		if s := r.sheet(2); !strings.Contains(s, `<x:pane xSplit="1" topLeftCell="B1" activePane="topRight" state="frozen"/>`) {
			t.Errorf("P: %s", s)
		}
	})
}

// TestSheetSetReviewCases: the independent review's cases. With no
// bookViews sheet 0 is active, so hiding it activates the next sheet
// (and writes the view); a hidden sheet's tab is never left selected,
// even when activeTab names no sheet; A1 over a frozen pane that does
// not parse, or over views none of which is frozen, is a no-op; A1
// unfreezes a second view that is frozen.
func TestSheetSetReviewCases(t *testing.T) {
	xlsxtest.Skip(t, func() {
		sel := `<sheetViews><sheetView tabSelected="1" workbookViewId="0"/></sheetViews>`
		for _, c := range []struct {
			name   string
			active int
		}{{"no stored activeTab", 0}, {"activeTab out of range", 7}} {
			b := xlsxtest.Book{ActiveTab: c.active, Sheets: []xlsxtest.Sheet{{Name: "A", Views: sel}, {Name: "B"}}}
			r := runOps(t, b, &ops.SheetSet{At: ops.AtSheet("sheet:A"), State: ops.Ptr("hidden")}).ok()
			if s := r.sheet(1); strings.Contains(s, "tabSelected") {
				t.Errorf("%s: hidden A still selected: %s", c.name, s)
			}
			wb, _ := r.ws.WorkbookTree()
			if s := string(wb.Bytes()); c.active == 0 && (!strings.Contains(s, `activeTab="1"`) || !strings.Contains(r.sheet(2), `tabSelected="1"`)) {
				t.Errorf("%s: B not made active: %s %s", c.name, s, r.sheet(2))
			}
		}
		noViews := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "A"}, {Name: "B"}}}
		noViews.NoBookViews = true
		r := runOps(t, noViews, &ops.SheetSet{At: ops.AtSheet("sheet:A"), State: ops.Ptr("hidden")}).ok()
		wb, _ := r.ws.WorkbookTree()
		if s := string(wb.Bytes()); !strings.Contains(s, `<bookViews><workbookView activeTab="1"/></bookViews><sheets>`) {
			t.Errorf("no bookViews: %s", s)
		}
		r = runOps(t, noViews, &ops.SheetReorder{At: ops.AtSheet("sheet:A"), To: ops.AtSheet("sheet:B"), Position: ops.After}).ok()
		wb, _ = r.ws.WorkbookTree()
		if s := string(wb.Bytes()); !strings.Contains(s, `<workbookView activeTab="1"/>`) {
			t.Errorf("reorder, no bookViews: %s", s)
		}

		broken := `<sheetViews><sheetView workbookViewId="0"><pane xSplit="abc" topLeftCell="B1" activePane="topRight" state="frozen"/></sheetView></sheetViews>`
		second := `<sheetViews><sheetView workbookViewId="0"/><sheetView workbookViewId="1"><pane xSplit="2" ySplit="2" topLeftCell="C3" activePane="bottomRight" state="frozen"/></sheetView></sheetViews>`
		r = runOps(t, xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "A", Views: broken}, {Name: "B", Views: second}}},
			&ops.SheetSet{At: ops.AtSheet("sheet:A"), Freeze: ops.Ptr("A1")},
			&ops.SheetSet{At: ops.AtSheet("sheet:B"), Freeze: ops.Ptr("A1")}).ok()
		if len(r.env[0].Changed) != 0 || !strings.Contains(r.sheet(1), `xSplit="abc"`) {
			t.Errorf("A1 over a pane that does not parse: %+v %s", r.env[0].Changed, r.sheet(1))
		}
		if s := r.sheet(2); strings.Contains(s, "pane") {
			t.Errorf("the second view is still frozen: %s", s)
		}
	})
}
