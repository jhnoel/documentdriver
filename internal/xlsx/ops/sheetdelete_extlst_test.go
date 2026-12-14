package ops_test

import (
	"errors"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// sparklineExt is an extLst holding one sparkline whose formula is f
// (raw markup: escaped text or a CDATA section), in Excel's markup.
func sparklineExt(f string) string {
	return `<extLst><ext uri="{05C60535-1F16-4fd2-B633-F4F36F0B64E0}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">` +
		`<x14:sparklineGroups xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:sparklineGroup><x14:sparklines>` +
		`<x14:sparkline><xm:f>` + f + `</xm:f><xm:sqref>H2</xm:sqref></x14:sparkline>` +
		`</x14:sparklines></x14:sparklineGroup></x14:sparklineGroups></ext></extLst>`
}

// TestSheetDeleteExtLstReferences checks that sheet.delete refuses for
// another worksheet's extLst only when one of its xm:f formulas really
// references the deleted sheet (a parsed sheet prefix, quoted or not,
// CDATA included), or does not lex and its text holds the name; a name
// that is only part of another sheet's name, or text outside a formula,
// lets the delete go ahead. ClosedXML's SparklineThemes workbook has
// sheets Accent and 'Accent Darker 25%', whose sparklines read the
// latter.
func TestSheetDeleteExtLstReferences(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, c := range []struct {
			name, gone, other, f string
			refused              bool
		}{
			{"a longer sheet name holding it", "Accent", "Accent Darker 25%", `'Accent Darker 25%'!A2:G2`, false},
			{"a longer name, unquoted", "Dark", "Darker", `Darker!A2:G2`, false},
			{"the name as a string literal", "Dark", "Other", `"Dark!A1"`, false},
			{"an unlexable formula without the name", "Dark", "Other", `Other!A2+(`, false},
			{"the name outside a formula", "Dark", "Other", `Other!A2:G2</xm:f><xm:sqref>Dark</xm:sqref><xm:f>Other!A3`, false},
			{"a quoted reference", "Q 1", "Other", `'Q 1'!A2:G2`, true},
			{"a quoted reference, other case", "Q 1", "Other", `'q 1'!$A$2:$G$2`, true},
			{"an apostrophe doubled", "Bob's", "Other", `'Bob''s'!A1:A3`, true},
			{"an unquoted reference", "Dark", "Other", `Dark!A2:G2`, true},
			{"a 3-D span end", "Dark", "Other", `SUM(Other:Dark!A1)`, true},
			{"a CDATA reference", "Q 1", "Other", `<![CDATA['Q 1'!A2:G2]]>`, true},
			{"an unlexable formula holding the name", "Dark", "Other", `Dark!A2+(`, true},
		} {
			t.Run(c.name, func(t *testing.T) {
				gone := xlsxtest.Sheet{Name: c.gone, Rows: `<row r="2"><c r="A2"><v>1</v></c></row>`}
				other := xlsxtest.Sheet{Name: c.other, Rows: `<row r="2"><c r="A2"><v>2</v></c></row>`, End: sparklineExt(c.f)}
				b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{gone, other}}
				r := runOps(t, b, &ops.SheetDelete{At: ops.AtSheet("sheet:" + c.gone)})
				if !c.refused {
					r.ok()
					return
				}
				r.refused(0, cli.CodeOperationFailed, "at")
				var rej *ops.Rejection
				if !errors.As(r.err, &rej) || !strings.Contains(rej.Detail, "extension list") {
					t.Errorf("refusal %+v does not name the extension list", rej)
				}
			})
		}
	})
}
