package formula

import "testing"

// TestSameReferences: two formula texts are the same references when
// they differ only in how sheet prefixes are spelt (quotes, a 3-D span
// quoted whole or apart, and with fold the case of a sheet name); a
// different sheet, cell, workbook prefix or any other byte makes them
// differ.
func TestSameReferences(t *testing.T) {
	for _, tc := range []struct {
		a, b string
		fold bool
		want bool
	}{
		{"'Sheet1'!A1+'Other'!B1", "Sheet1!A1+'Other'!B1", false, true},
		{"'Sheet1:Sheet3'!A1", "Sheet1:Sheet3!A1", false, true},
		{"'Sheet1':'Sheet3'!A1", "'Sheet1:Sheet3'!A1", false, true},
		{"SUM('Sheet1'!A1:B2)", "SUM(Sheet1!A1:B2)", false, true},
		{"'Sheet1'!Rate", "Sheet1!Rate", false, true},
		{"sheet1!#REF!", "Sheet1!#REF!", true, true},
		{"sheet1!#REF!", "Sheet1!#REF!", false, false},
		{"Sheet1!A1", "Sheet2!A1", true, false},
		{"Sheet1!A1", "Sheet1!A2", false, false},
		{"Sheet1:Sheet3!A1", "Sheet1:Sheet4!A1", false, false},
		{"Sheet1!A1", "Sheet1:Sheet3!A1", false, false},
		{"[1]Sheet1!A1", "[1]'Sheet1'!A1", false, false},
		{"[1]Sheet1!A1", "[2]Sheet1!A1", false, false},
		{"Sheet1!A1", "A1", false, false},
		{"Sheet1!A1+1", "Sheet1!A1+2", false, false},
		{`"'Sheet1'!A1"`, `"Sheet1!A1"`, false, false},
		{"Sheet1!A1 + 1", "Sheet1!A1+1", false, false},
	} {
		if got := SameReferences(tc.a, tc.b, tc.fold); got != tc.want {
			t.Errorf("SameReferences(%q, %q, %v) = %v, want %v", tc.a, tc.b, tc.fold, got, tc.want)
		}
		if got := SameReferences(tc.b, tc.a, tc.fold); got != tc.want {
			t.Errorf("SameReferences(%q, %q, %v) = %v, want %v", tc.b, tc.a, tc.fold, got, tc.want)
		}
	}
}
