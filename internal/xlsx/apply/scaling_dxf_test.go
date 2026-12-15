package apply

import (
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// dxfScanBook is a workbook of sheets sheets of 20 rows (xlsxtest.Grid),
// each with a conditional format naming dxfs entry 0, so the dxf scan
// (ruling C13) tokenises every one.
func dxfScanBook(t testing.TB, sheets int) string {
	t.Helper()
	b := xlsxtest.Book{SST: []string{"<t>x</t>"}, Dxfs: cfDxfs[:2]}
	for i := range sheets {
		b.Sheets = append(b.Sheets, xlsxtest.Sheet{Name: "Sheet" + strconv.Itoa(i+1), Rows: xlsxtest.Grid(20, 10),
			Tail: `<conditionalFormatting sqref="A1:A20"><cfRule type="cellIs" dxfId="0" priority="1" operator="greaterThan"><formula>0</formula></cfRule></conditionalFormatting>`})
	}
	p, err := b.Write(t.TempDir(), "dxf.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// TestScalingDxfScan (ruling C13): a plan with one dxfs append scans
// every sheet once for references past the list's end; on a workbook of
// four times the sheets (units of 50 sheets per 1000) its bytes and
// allocations grow linearly.
func TestScalingDxfScan(t *testing.T) {
	xlsxtest.Skip(t, func() {
		laws.Scales(t, "xlsx apply range.set_conditional_format, a new dxf, many sheets", func(n int) (func() error, error) {
			in := dxfScanBook(t, n/50)
			p := ops.NewPlan(setCF("Sheet1!J1:J5", madeDxfA))
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
	})
}
