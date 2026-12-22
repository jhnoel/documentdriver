package edit

import (
	"strings"
	"testing"
)

// TestBuiltInFormatIDs: a built-in number format is written by its id
// only when the file's numFmts leave that id its built-in code, or for a
// written date a code of the same kind; else by a custom format with the
// code.
func TestBuiltInFormatIDs(t *testing.T) {
	const xf = `<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>`
	code := "0.00"
	for _, tc := range []struct {
		name         string
		fmts         map[int]string
		date, number string // the ids WithNumFmt(14) and the code 0.00 get
		made         bool   // a numFmt is appended
	}{
		{"none", nil, "14", "2", false},
		{"same code", map[int]string{14: "mm-dd-yy", 2: "0.00"}, "14", "2", false},
		{"another date code", map[int]string{14: "dd/mm/yyyy"}, "14", "2", false},
		{"date with time", map[int]string{14: "dd/mm/yyyy hh:mm", 2: "yyyy"}, "164", "164", true},
		{"other code", map[int]string{14: "0.0", 2: "yyyy"}, "164", "164", true},
		{"custom has it", map[int]string{14: "0.0", 2: "yyyy", 170: "0.00", 171: "mm-dd-yy"}, "171", "170", false},
	} {
		table := StyleTable{NumFmts: tc.fmts, XFs: []string{xf}}
		date, err := PlanNumFmt(table, 0, 14)
		if err != nil {
			t.Fatal(err)
		}
		number, err := PlanFormat(table, 0, CellFormat{NumberFormat: &code})
		if err != nil {
			t.Fatal(err)
		}
		if !strings.Contains(date.NewXF, `numFmtId="`+tc.date+`"`) || (date.NewNumFmt != "") != tc.made {
			t.Errorf("%s: date %+v", tc.name, date)
		}
		if !strings.Contains(number.NewXF, `numFmtId="`+tc.number+`"`) || (number.NewNumFmt != "") != tc.made {
			t.Errorf("%s: number %+v", tc.name, number)
		}
		if tc.made && (date.NewNumFmt != `<numFmt numFmtId="164" formatCode="mm-dd-yy"/>` || number.NewNumFmt != `<numFmt numFmtId="164" formatCode="0.00"/>`) {
			t.Errorf("%s: %q, %q", tc.name, date.NewNumFmt, number.NewNumFmt)
		}
	}
}
