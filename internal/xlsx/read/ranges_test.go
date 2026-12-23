package read

import (
	"encoding/json"
	"errors"
	"fmt"
	"math/rand/v2"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// Ranges against Cells: what one scan of a sheet returns for many ranges
// is what a read of each returns.

const busyRows = 40

// busySheet is a worksheet with every kind of cell and unit a cut read
// counts, some of them defective; latePrefix declares a namespace in a
// late row.
func busySheet(latePrefix bool) string {
	var b strings.Builder
	b.WriteString(xmlDecl + `<worksheet ` + xmlnsS + `><sheetData>`)
	for r := 1; r <= busyRows; r++ {
		if r%11 == 0 {
			continue // no row at all
		}
		attrs := ""
		if latePrefix && r == 30 {
			attrs = ` xmlns:q="urn:q"`
		}
		if r%7 == 0 {
			attrs += ` hidden="1"`
		}
		fmt.Fprintf(&b, `<row r="%d"%s><c r="A%d" t="s"><v>%d</v></c>`, r, attrs, r, r%3)
		switch r {
		case 2:
			b.WriteString(`<c r="B2" cm="1"><f t="array" ref="B2:D4">SEQUENCE(3,3)</f><v>1</v></c><c r="C2"><v>2</v></c><c r="D2"><v>3</v></c>`)
		case 3, 4:
			fmt.Fprintf(&b, `<c r="B%d"><v>4</v></c><c r="C%d"><v>5</v></c><c r="D%d"><v>6</v></c>`, r, r, r)
		default:
			fmt.Fprintf(&b, `<c r="B%d" t="inlineStr"><is><t>%s</t></is></c><c r="D%d" s="1"/>`, r, strings.Repeat("text ", r%5), r)
		}
		// Two shared groups that use one index again.
		switch {
		case r == 5 || r == 20:
			fmt.Fprintf(&b, `<c r="F%d"><f t="shared" ref="F%d:F%d" si="0">A%d*%d</f><v>1</v></c>`, r, r, r+9, r, r)
		case r > 5 && r < 15 || r > 20 && r < 30:
			fmt.Fprintf(&b, `<c r="F%d"><f t="shared" si="0"/><v>1</v></c>`, r)
		default:
			fmt.Fprintf(&b, `<c r="F%d"><f>SUM(A%d:D%d)</f></c>`, r, r, r)
		}
		if r == 9 {
			b.WriteString(`<c r="E9"><v>out of order</v></c><c r="H8"><v>1</v></c>`)
		}
		b.WriteString(`</row>`)
	}
	b.WriteString(`<row r="3"><c r="A3"><v>again</v></c></row></sheetData><mergeCells>`)
	for r := 1; r <= busyRows; r += 3 {
		fmt.Fprintf(&b, `<mergeCell ref="A%d:B%d"/>`, r, r+r%4)
	}
	b.WriteString(`<mergeCell ref="H50:J60"/></mergeCells>` +
		`<conditionalFormatting sqref="C3:C9 A20:B21"><cfRule type="cellIs" priority="1" operator="greaterThan"><formula>3</formula></cfRule></conditionalFormatting>` +
		`<dataValidations count="1"><dataValidation type="whole" sqref="D1:D5 F12"><formula1>1</formula1><formula2>9</formula2></dataValidation></dataValidations><hyperlinks>` +
		`<hyperlink ref="G1:G45" location="Other!A1"/>`)
	for r := 2; r <= busyRows; r += 4 {
		fmt.Fprintf(&b, `<hyperlink ref="%s%d" location="Other!A%d" display="d%d"/>`, formula.ColumnName(1+r%6), r, r, r)
	}
	b.WriteString(`<hyperlink ref="A1" r:id="rIdNone"/></hyperlinks></worksheet>`)
	return b.String()
}

// busyBook is a workbook of two busy sheets, a chart sheet and a sheet
// that stops being well formed.
func busyBook(t *testing.T) []byte {
	t.Helper()
	data, err := zipParts(fx{
		sst: []string{"<t>zero</t>", "<t>one &amp; one</t>", "<t></t>"},
		sheets: []fxSheet{
			{name: "Busy", raw: busySheet(false)},
			{name: "Other", raw: busySheet(true)},
			{name: "Chart", kind: "chartsheet"},
			{name: "Broken", raw: xmlDecl + `<worksheet ` + xmlnsS + `><sheetData><row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><v>2</v></row></sheetData></worksheet>`},
		},
	}.parts())
	if err != nil {
		t.Fatal(err)
	}
	return data
}

// shownRange is a range's read as compared: its JSON, or its error.
func shownRange(t *testing.T, cells *CellMap, cut *Truncated, links []HyperlinkEntry, err error) string {
	t.Helper()
	if err != nil {
		return "error: " + err.Error()
	}
	b, err := json.Marshal([]any{cells, cut, links})
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// checkRanges compares a read of ids together with a read of each on its
// own, with and without hyperlinks, and returns how many were cut and
// how many failed.
func checkRanges(t *testing.T, data []byte, ids []string, limit, maxOutput int) (cut, failed int) {
	t.Helper()
	opt := Options{MaxOutput: maxOutput}
	for _, links := range []bool{false, true} {
		got := make([]string, len(ids))
		err := Ranges(data, ids, RangesRequest{Limit: limit, Hyperlinks: links}, opt, func(i int, r RangeRead, err error) error {
			if got[i] != "" {
				t.Errorf("%s is given twice", ids[i])
			}
			got[i] = shownRange(t, r.Cells, r.Truncated, r.Hyperlinks, err)
			return nil
		})
		if err != nil {
			t.Fatal(err)
		}
		for i, id := range ids {
			c, err := Cells(data, CellsRequest{Range: id, Limit: limit, CellsOnly: !links}, opt)
			if err != nil {
				failed++
				c = &CellsResult{}
			} else if c.Truncated != nil {
				cut++
			}
			if want := shownRange(t, c.Cells, c.Truncated, c.Hyperlinks, err); got[i] != want {
				t.Errorf("%s, limit %d, output %d, hyperlinks %v, among %q:\ngot  %s\nwant %s", id, limit, maxOutput, links, ids, got[i], want)
			}
		}
	}
	return cut, failed
}

// randomRanges are n ranges on sheets, of every kind and size.
func randomRanges(r *rand.Rand, n int, sheets ...string) []string {
	var ids []string
	for range n {
		sheet := sheets[r.IntN(len(sheets))]
		r1, c1 := 1+r.IntN(busyRows+12), 1+r.IntN(9)
		r2, a, b := r1+r.IntN(25), formula.ColumnName(c1), formula.ColumnName(c1+r.IntN(6))
		var at string
		switch r.IntN(8) {
		case 0:
			at = fmt.Sprintf("%d:%d", r1, r2)
		case 1:
			at = a + ":" + b
		case 2, 3, 4:
			at = fmt.Sprintf("%s%d", a, r1)
		case 5:
			at = fmt.Sprintf("%s%d:%s%d", a, r1, b, r1)
		default:
			at = fmt.Sprintf("%s%d:%s%d", a, r1, b, r2)
		}
		ids = append(ids, sheet+"!"+at)
	}
	return ids
}

func TestRangesReadAsEachAlone(t *testing.T) {
	data := busyBook(t)
	cut, failed := 0, 0
	for seed := range uint64(8) {
		r := rand.New(rand.NewPCG(seed, 1)) //nolint:gosec // G404: a test's fixed sequence
		for _, c := range [][2]int{{0, 0}, {1, 0}, {7, 0}, {30, 0}, {0, 60}, {0, 400}, {12, 700}} {
			n, f := checkRanges(t, data, randomRanges(r, 25, "Busy", "Other"), c[0], c[1])
			cut, failed = cut+n, failed+f
		}
	}
	if cut < 30 || failed < 30 {
		t.Errorf("%d cut and %d failed reads: the cases do not cover both", cut, failed)
	}
}

func TestRangesNotReadTogether(t *testing.T) {
	data := busyBook(t)
	r := rand.New(rand.NewPCG(5, 5)) //nolint:gosec // G404: a test's fixed sequence
	ids := append([]string{"Busy!A1", "Chart!A1", "Broken!A1", "sheet:Other", "Broken!A2", "Missing!A1", "Broken!A1:A9", "not an address", "Busy!A1", "Chart!B2", "busy!F6"},
		randomRanges(r, 8, "Other", "Broken")...)
	for _, limit := range []int{0, 3} {
		if _, failed := checkRanges(t, data, ids, limit, 0); failed == 0 {
			t.Error("no read failed")
		}
	}
	checkRanges(t, []byte("not a package"), []string{"A!A1", "A!A2"}, 0, 0)
	// each's error ends the read.
	stop, calls := errors.New("stop"), 0
	err := Ranges(data, []string{"Busy!A1", "Busy!A2", "Chart!A1"}, RangesRequest{}, Options{}, func(int, RangeRead, error) error { calls++; return stop })
	if !errors.Is(err, stop) || calls != 1 {
		t.Errorf("Ranges = %v after %d calls", err, calls)
	}
}

// TestScalingRanges: reading many ranges of one sheet costs one scan of
// it, not a scan a range.
func TestScalingRanges(t *testing.T) {
	for _, links := range []bool{false, true} {
		laws.Scales(t, fmt.Sprintf("xlsx read of many ranges, hyperlinks %v", links), func(n int) (func() error, error) {
			data, _, _, _ := scaleBook(t, n, 6)
			var ids []string
			for r := 1; r <= n; r += 2 {
				ids = append(ids, fmt.Sprintf("Big!B%d", r))
			}
			return func() error {
				return Ranges(data, ids, RangesRequest{Limit: DefaultLimit, Hyperlinks: links}, Options{}, func(_ int, _ RangeRead, err error) error { return err })
			}, nil
		})
	}
}
