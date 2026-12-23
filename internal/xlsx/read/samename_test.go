package read

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestSheetsWithOneName checks that a sheet whose name an earlier one
// has, in any case, gets a note, and that the name means the first.
func TestSheetsWithOneName(t *testing.T) {
	data, err := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S"}, {Name: "Other"}, {Name: "s"}, {Name: "\u017f"}}}.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	b, err := openBook(data, Options{})
	if err != nil {
		t.Fatal(err)
	}
	defer b.Close()
	var at []string
	for _, n := range b.Notes.List() {
		if n.Reason == "an earlier sheet has the same name: addresses with it mean the first one" {
			at = append(at, n.At)
		}
	}
	if len(at) != 2 || at[0] != model.SheetID("s") || at[1] != model.SheetID("\u017f") {
		t.Errorf("notes at %q", at)
	}
	if s, ok := b.Sheet("s"); !ok || s.Pos != 0 {
		t.Errorf("sheet s is %+v, %v; want the first", s, ok)
	}
}
