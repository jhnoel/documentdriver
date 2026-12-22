package ops

import "testing"

func TestRenameKernelChunk(t *testing.T) {
	src := `<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="2"><c r="B2"><f>'B&#117;dget'!A1&amp;"x"</f></c><c r="C2"><f t="shared" si="0"/></c></row></sheetData></worksheet>`
	got, err := RenameInSheet(src, "Budget", "New Name")
	if err != nil || len(got) != 1 || got[0] != (FormulaRename{Row: 2, Col: 2, Text: `'New Name'!A1&"x"`}) {
		t.Fatalf("got %+v, %v", got, err)
	}
	if _, err := RenameInSheet(`<worksheet>Budget`, "Budget", "New"); err == nil {
		t.Fatal("expected malformed XML error")
	}
	if got := RenameText(`"Budget!A1"+Budget!A1`, "Budget", "New"); got != `"Budget!A1"+New!A1` {
		t.Fatalf("RenameText: %s", got)
	}
}

// TestRenameInSheetNames: a formula cell follows the rename whatever the
// old name is: with apostrophes, which a reference spells doubled, and
// with letters whose cases are more than two (the final sigma), on a
// sheet whose text holds no entity.
func TestRenameInSheetNames(t *testing.T) {
	for _, c := range []struct{ old, ref string }{
		{"Bob's", "'Bob''s'"},
		{"a''b", "'a''''b'"},
		{"BOB'S", "'bob''s'"},
		{"ΟΔΟΣ", "οδος"},
	} {
		src := `<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><f>` + c.ref + `!B2+1</f></c></row></sheetData></worksheet>`
		got, err := RenameInSheet(src, c.old, "New")
		if err != nil || len(got) != 1 || got[0].Text != "New!B2+1" {
			t.Errorf("%s renamed in %s!B2+1: %+v, %v", c.old, c.ref, got, err)
		}
	}
}
