package apply

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// tableScaleBook is a workbook of rows data rows under a header row of
// ten text cells on Budget (with the table Sales over them when table),
// rows formula cells on Calc that name the table Sales2 (so that the
// reference scan of a delete of Sales lexes each), and rows defined
// names.
func tableScaleBook(t testing.TB, rows int, table bool) string {
	t.Helper()
	var data, calc, names strings.Builder
	data.WriteString(`<row r="1">`)
	for c := 1; c <= 10; c++ {
		data.WriteString(`<c r="` + model.CellKey(1, c) + `" t="inlineStr"><is><t>Col ` + strconv.Itoa(c) + `</t></is></c>`)
	}
	data.WriteString(`</row>`)
	for r := 2; r <= rows+1; r++ {
		data.WriteString(`<row r="` + strconv.Itoa(r) + `">`)
		for c := 1; c <= 10; c++ {
			data.WriteString(`<c r="` + model.CellKey(r, c) + `"><v>` + strconv.Itoa(r*100+c) + `</v></c>`)
		}
		data.WriteString(`</row>`)
		calc.WriteString(`<row r="` + strconv.Itoa(r) + `"><c r="A` + strconv.Itoa(r) + `"><f>SUM(Sales2[a])+Budget!A` + strconv.Itoa(r) + `</f><v>1</v></c></row>`)
		names.WriteString(`<definedName name="n` + strconv.Itoa(r) + `">Budget!$A$` + strconv.Itoa(r) + `</definedName>`)
	}
	sheets := []xlsxtest.Sheet{
		{Name: "Budget", Rows: data.String()},
		{Name: "Calc", Rows: calc.String()},
		{Name: "Other", Rows: `<row r="1"><c r="A1" t="inlineStr"><is><t>a</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row>`,
			Tables: []string{`<table id="1" name="Sales2" displayName="Sales2" ref="A1:A2" totalsRowShown="0"><autoFilter ref="A1:A2"/><tableColumns count="1"><tableColumn id="1" name="a"/></tableColumns><tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`}},
	}
	if table {
		var cols strings.Builder
		for c := 1; c <= 10; c++ {
			cols.WriteString(`<tableColumn id="` + strconv.Itoa(c) + `" name="Col ` + strconv.Itoa(c) + `"/>`)
		}
		ref := "A1:J" + strconv.Itoa(rows+1)
		sheets[0].Tables = []string{`<table id="2" name="Sales" displayName="Sales" ref="` + ref + `" totalsRowShown="0"><autoFilter ref="` + ref + `"/><tableColumns count="10">` + cols.String() + `</tableColumns><tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>`}
	}
	p, err := xlsxtest.Book{DefinedNames: names.String(), Sheets: sheets}.Write(t.TempDir(), "tables.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// TestScalingTables: table.add over every row of a sheet and
// table.delete, whose reference scan reads every formula cell and
// defined name of the workbook, are linear in the workbook (units of 25
// rows, formulas and names), in bytes and allocations.
func TestScalingTables(t *testing.T) {
	xlsxtest.Skip(t, func() {
		laws.Scales(t, "xlsx apply table.add, many rows and names", func(n int) (func() error, error) {
			in := tableScaleBook(t, n*25, false)
			p := ops.NewPlan(&ops.TableAdd{At: ops.AtRange("Budget!A1:J" + strconv.Itoa(n*25+1)), Name: "Sales"})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply table.delete, many formulas and names", func(n int) (func() error, error) {
			in := tableScaleBook(t, n*25, true)
			p := ops.NewPlan(&ops.TableDelete{At: ops.AtTable("table:Sales")})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.TimeScales(t, "xlsx apply table.delete, many formulas and names", func(n int) (func() error, error) {
			in := tableScaleBook(t, n*25, true)
			p := ops.NewPlan(&ops.TableDelete{At: ops.AtTable("table:Sales")})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
	})
}
