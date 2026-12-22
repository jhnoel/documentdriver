package shift

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestOtherSheetShared: a shared group on another sheet stays shared
// while every member reads true from the shifted master; else each
// member becomes a plain formula reading what it read before the edit.
func TestOtherSheetShared(t *testing.T) {
	const head = `<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>`
	doc := func(master string) string {
		return head + `<row r="1"><c r="B1"><f t="shared" ref="B1:B3" si="0">` + master + `</f></c><c r="C1"><f>Budget!A4</f></c></row>` +
			`<row r="2"><c r="B2"><f t="shared" si="0"/></c></row><row r="3"><c r="B3"><f t="shared" si="0"/></c></row></sheetData></worksheet>`
	}
	insert := func(at int) formula.Edit {
		return formula.Edit{Sheet: "Budget", Kind: formula.InsertRows, At: at, Count: 1}
	}
	for _, c := range []struct {
		name, master string
		e            formula.Edit
		want         []FormulaEdit
		adjusted     int
		refErrors    string
	}{
		{"insert before every reference", "Budget!A3", insert(3), []FormulaEdit{{1, 2, "Budget!A4", false}, {1, 3, "Budget!A5", false}}, 2, ""},
		{"insert between references", "Budget!A3", insert(5), []FormulaEdit{{1, 2, "Budget!A3", true}, {2, 2, "Budget!A4", true}, {3, 2, "Budget!A6", true}}, 2, ""},
		{"delete a member's reference", "Budget!A3", insert(4).Inverse(),
			[]FormulaEdit{{1, 2, "Budget!A3", true}, {1, 3, "Budget!#REF!", false}, {2, 2, "Budget!#REF!", true}, {3, 2, "Budget!A4", true}}, 3, "C1,B2"},
		{"delete the master's reference", "Budget!A3", insert(3).Inverse(),
			[]FormulaEdit{{1, 2, "Budget!#REF!", true}, {1, 3, "Budget!A3", false}, {2, 2, "Budget!A3", true}, {3, 2, "Budget!A4", true}}, 4, "B1"},
		{"absolute reference", "Budget!$A$5", insert(5), []FormulaEdit{{1, 2, "Budget!$A$6", false}}, 1, ""},
		{"reads its own sheet", "A3", insert(5), nil, 0, ""},
	} {
		edits, stats, err := OtherSheet(doc(c.master), formula.Sheets{Own: "Other", Order: []string{"Budget", "Other"}}, c.e)
		if err != nil || !slices.Equal(edits, c.want) || stats.Adjusted != c.adjusted || strings.Join(stats.RefErrors, ",") != c.refErrors {
			t.Errorf("%s: %+v %+v %v", c.name, edits, stats, err)
		}
	}
}
