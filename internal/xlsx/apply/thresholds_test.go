package apply

import (
	"errors"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// thresholdBook has a colour scale on Budget whose thresholds are a
// minimum, a percent, a formula of the sheet itself and one of Other, and
// an icon set with number thresholds and a formula of Other after "=".
func thresholdBook() xlsxtest.Book {
	return xlsxtest.Book{Sheets: []xlsxtest.Sheet{
		{Name: "Budget", Dimension: "A5", Rows: `<row r="5"><c r="A5"><v>1</v></c></row>`,
			Tail: `<conditionalFormatting sqref="A1:A9"><cfRule type="colorScale" priority="1"><colorScale>` +
				`<cfvo type="min" val="B5"/><cfvo type="percent" val="50"/><cfvo type="formula" val="$C$5&gt;0"/>` +
				`<cfvo type='num' val='Other!$A$5&amp;"&apos;"'/></colorScale></cfRule>` +
				`<cfRule type="iconSet" priority="2"><iconSet><cfvo type="percentile" val="33.0"/><cfvo type="num" val=" 1E+3"/><cfvo type="formula" val="=Other!$C$5"/></iconSet></cfRule></conditionalFormatting>`},
		{Name: "Other", Dimension: "A5", Rows: `<row r="5"><c r="A5"><v>5</v></c></row>`},
	}}
}

// TestThresholdFormulas: the formula of a conditional format threshold
// follows a row insert on its own sheet and on another, a sheet rename
// and a sheet delete, escaped for its attribute; numbers stay as written.
func TestThresholdFormulas(t *testing.T) {
	const own, other = `val="$C$5&gt;0"`, `val='Other!$A$5&amp;"&apos;"'`
	const signed = `val="=Other!$C$5"`
	for _, c := range []struct {
		name string
		op   ops.Spec
		want []string
	}{
		{"own sheet", &ops.RowInsert{At: ops.AtRows("Budget!2:2"), Position: "before"}, []string{`val="$C$6&gt;0"`, other, signed}},
		{"other sheet", &ops.RowInsert{At: ops.AtRows("Other!2:2"), Position: "before"}, []string{own, `val='Other!$A$6&amp;"&apos;"'`, `val="=Other!$C$6"`}},
		{"rename", &ops.SheetRename{At: ops.AtSheet("sheet:Other"), Name: "Two words"}, []string{own, `val='&apos;Two words&apos;!$A$5&amp;"&apos;"'`, `val="='Two words'!$C$5"`}},
		{"delete", &ops.SheetDelete{At: ops.AtSheet("sheet:Other")}, []string{own, `val='#REF!&amp;"&apos;"'`, `val="=#REF!"`}},
	} {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				_, _, after, err := tbRun(t, thresholdBook(), c.op)
				if err != nil {
					t.Fatal(err)
				}
				x := partOf(t, after, "xl/worksheets/sheet1.xml")
				for _, w := range append(c.want, `type="min" val="B5"`, `val="50"`, `val="33.0"`, `val=" 1E+3"`) {
					if !strings.Contains(x, w) {
						t.Errorf("no %s in\n%s", w, x)
					}
				}
			})
		})
	}
}

// TestThresholdTableDelete: a threshold that refers to a table keeps the
// table from being deleted.
func TestThresholdTableDelete(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Budget", Dimension: "A1:A2",
			Rows:   `<row r="1"><c r="A1" t="inlineStr"><is><t>Qty</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row>`,
			Tail:   `<conditionalFormatting sqref="D1"><cfRule type="dataBar" priority="1"><dataBar><cfvo type="min"/><cfvo type="formula" val="MAX(Sales[Qty])"/><color rgb="FF638EC6"/></dataBar></cfRule></conditionalFormatting>`,
			Tables: []string{`<table id="1" name="Sales" displayName="Sales" ref="A1:A2"><tableColumns count="1"><tableColumn id="1" name="Qty"/></tableColumns></table>`}}}}
		_, _, _, err := tbRun(t, b, &ops.TableDelete{At: ops.AtTable("table:Sales")})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeOperationFailed || e.Detail != "conditional format sheet:Budget" {
			t.Errorf("got %v, want the conditional format to refuse", err)
		}
	})
}
