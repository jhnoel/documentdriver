package formula

import "testing"

// TestRenameKeepsQuoting (hunt4 finding 9): a rename changes only the
// sheet name of a prefix that names the renamed sheet. A sheet written
// in quotes it does not need stays quoted, a 3-D span keeps its ends
// quoted apart, and a prefix naming another sheet keeps its bytes; a
// name that needs quotes still gets them, and quotes a name needed are
// dropped when the new name does not.
func TestRenameKeepsQuoting(t *testing.T) {
	for _, tc := range []struct{ src, old, new, want string }{
		{"'Sheet1'!$A$1:$T$63", "Sheet1", "Hunt Tmp", "'Hunt Tmp'!$A$1:$T$63"},
		{"'Sheet1'!A1", "Sheet1", "Tmp", "'Tmp'!A1"},
		{"'Sheet1'!A1+Sheet1!B1", "Sheet1", "Tmp", "'Tmp'!A1+Tmp!B1"},
		{"'Other'!A1+Sheet1!B1+'Other'!Rate", "Sheet1", "X", "'Other'!A1+X!B1+'Other'!Rate"},
		{"'time (pnrst)':'time (misc) - last'!B1:B1", "time (misc) - last", "Hunt Tmp", "'time (pnrst)':'Hunt Tmp'!B1:B1"},
		{"'Jan:Mar'!A1", "Mar", "Apr", "'Jan:Apr'!A1"},
		{"'Jan':'Mar'!A1", "Mar", "Apr", "'Jan':'Apr'!A1"},
		{"SUM('Jan:Mar'!A1)", "Jan", "My Sheet", "SUM('My Sheet:Mar'!A1)"},
		{"'Sheet1'!A1", "Sheet1", "Bob's", "'Bob''s'!A1"},
		// Quotes the old name needed go when the new one needs none.
		{"'My Sheet'!A1", "My Sheet", "Plain", "Plain!A1"},
		{"'Q 1'!A1", "Q 1", "A1", "'A1'!A1"},
	} {
		if got := Rename(tc.src, tc.old, tc.new); got != tc.want {
			t.Errorf("Rename(%q, %q, %q) = %q, want %q", tc.src, tc.old, tc.new, got, tc.want)
		}
	}
}

// TestRenameThereAndBack is the sequencing law of sheet.rename on
// formula text: renaming A to B and B back to A restores the bytes
// whenever the reference spells A as the sheet does and B can keep the
// quoting A was written with (a quoted A whose quotes were a choice
// needs a B that needs none: 'Sheet1' to 'Hunt Tmp' and back is
// Sheet1, as Sheet1 to 'Hunt Tmp' and back must be).
func TestRenameThereAndBack(t *testing.T) {
	for _, tc := range []struct{ src, a, b string }{
		{"'Sheet1'!$A$1:$T$63*2", "Sheet1", "Tmp"},
		{"Sheet1!A1+'Sheet1'!B2", "Sheet1", "Tmp"},
		{"Feb!A1+'My Sheet'!B2", "Feb", "Q 1"},
		{"Feb!A1+'My Sheet'!B2", "My Sheet", "Q 1"},
		{"Feb!A1+'My Sheet'!B2", "My Sheet", "Plain"},
		{"SUM('time (pnrst)':'time (misc) - last'!B1:B1)", "time (misc) - last", "Hunt Tmp"},
		{"SUM('time (pnrst)':'time (misc) - last'!B1:B1)", "time (pnrst)", "Tmp"},
		{"SUM('Jan:Mar'!A1)+'Jan':'Mar'!B2", "Mar", "Apr"},
		{"SUM('Jan:Mar'!A1)+'Jan':'Mar'!B2", "Jan", "Qx"},
		{"rate_a:Jan:Feb!A1", "Feb", "Q 1"},
		{"rate_a:'Jan':'Q 1'!A1", "Q 1", "Feb2"},
		{"A:Gone:Mar!A1", "Gone", "Feb"},
	} {
		there := Rename(tc.src, tc.a, tc.b)
		if there == tc.src {
			t.Errorf("Rename(%q, %q, %q) changed nothing", tc.src, tc.a, tc.b)
		}
		if back := Rename(there, tc.b, tc.a); back != tc.src {
			t.Errorf("%q: %s to %s gives %q, and back %q", tc.src, tc.a, tc.b, there, back)
		}
	}
}
