package xlsxcli

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestDeletedInputOnly checks hunt2 finding 8 through the command line:
// deleted lists only the sheets, names, rows and columns the input had,
// under the input's addresses (docs/contract.md §4); what an earlier op
// of the plan made and a later one deleted is left out, and a plan
// that leaves the bytes as they were saves nothing. A row or column
// that held nothing is not listed (ruling C-batch3-9).
func TestDeletedInputOnly(t *testing.T) {
	rows := ""
	for r := 1; r <= 9; r++ {
		rows += `<row r="` + string(rune('0'+r)) + `"><c r="A` + string(rune('0'+r)) + `"><v>` + string(rune('0'+r)) + `</v></c></row>`
	}
	book := xlsxtest.Book{
		Sheets:       []xlsxtest.Sheet{{Name: "Budget", Rows: rows}, {Name: "Old", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`}},
		DefinedNames: `<definedName name="Keep">Budget!$A$1</definedName>`,
	}
	withB := book
	withB.Sheets = []xlsxtest.Sheet{{Name: "Budget", Rows: `<row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c></row>`}, book.Sheets[1]}
	for _, tc := range []struct {
		name, plan string
		deleted    []string
		noop       bool
		// book is the input when set, else book.
		book *xlsxtest.Book
	}{
		{name: "made and deleted", noop: true, deleted: []string{},
			plan: `{"ops":[{"op":"sheet.add","name":"T","as":"t"},{"op":"cell.set","at":"T!A1","value":1},{"op":"sheet.delete","at":"$t"},` +
				`{"op":"name.add","name":"Tmp","refers_to":"=Budget!A1"},{"op":"name.delete","at":"name:Tmp"},` +
				`{"op":"row.insert","at":"Budget!1:1","position":"after"},{"op":"row.delete","at":"Budget!2:2"}]}`},
		{name: "rows across an insert", deleted: []string{"Budget!2:3"},
			plan: `{"ops":[{"op":"row.insert","at":"Budget!2:2","position":"before"},{"op":"row.delete","at":"Budget!2:4"}]}`},
		{name: "rows deleted twice", deleted: []string{"Budget!5:5", "Budget!6:6"},
			plan: `{"ops":[{"op":"row.delete","at":"Budget!5:5"},{"op":"row.delete","at":"Budget!5:5"}]}`},
		{name: "rows across an earlier delete", deleted: []string{"Budget!3:3", "Budget!2:2", "Budget!4:4"},
			plan: `{"ops":[{"op":"row.delete","at":"Budget!3:3"},{"op":"row.delete","at":"Budget!2:3"}]}`},
		// Input numbering across an insert: column B of withB holds
		// Budget!B1, so deleting it lists it under its input address.
		{name: "columns across an insert", deleted: []string{"Budget!B:B"}, book: &withB,
			plan: `{"ops":[{"op":"column.insert","at":"Budget!B:B","position":"before"},{"op":"column.delete","at":"Budget!B:C"}]}`},
		// Column B of book holds nothing, so read shows nothing there and
		// the plan leaves every byte as it was: deleted is empty and
		// nothing is saved (ruling C-batch3-9, superseding the row that
		// listed Budget!B:B beside parts []: a row or column that held
		// nothing is not listed).
		{name: "an empty column across an insert", deleted: []string{}, noop: true,
			plan: `{"ops":[{"op":"column.insert","at":"Budget!B:B","position":"before"},{"op":"column.delete","at":"Budget!B:C"}]}`},
		{name: "renamed sheet", deleted: []string{"sheet:Budget", "Budget!5:5", "sheet:Old"}, // ruling C14: the rename lists sheet:Budget
			plan: `{"ops":[{"op":"sheet.rename","at":"sheet:Budget","name":"Plan"},{"op":"row.delete","at":"Plan!5:5"},` +
				`{"op":"sheet.rename","at":"sheet:Old","name":"New"},{"op":"sheet.delete","at":"sheet:New"}]}`},
		{name: "input name", deleted: []string{"name:Keep"},
			plan: `{"ops":[{"op":"name.add","name":"Tmp","refers_to":"=Budget!A1"},{"op":"name.delete","at":"name:Tmp"},{"op":"name.delete","at":"name:Keep"}]}`},
		{name: "sheet made renamed deleted", deleted: []string{}, noop: true,
			plan: `{"ops":[{"op":"sheet.add","name":"T","as":"t"},{"op":"sheet.rename","at":"$t","name":"U"},{"op":"row.delete","at":"U!1:1"},{"op":"sheet.delete","at":"sheet:U"}]}`},
	} {
		t.Run(tc.name, func(t *testing.T) {
			dir := t.TempDir()
			input := book
			if tc.book != nil {
				input = *tc.book
			}
			in, err := input.Write(dir, "in.xlsx")
			if err != nil {
				t.Fatal(err)
			}
			before, err := os.ReadFile(in)
			if err != nil {
				t.Fatal(err)
			}
			plan := filepath.Join(dir, "plan.json")
			if err := os.WriteFile(plan, []byte(tc.plan), 0o600); err != nil {
				t.Fatal(err)
			}
			var stdout, stderr bytes.Buffer
			if code := run([]string{"apply", in, plan}, &stdout, &stderr); code != 0 {
				t.Fatalf("exit %d: %s", code, stderr.String())
			}
			var res struct {
				Saved   *string           `json:"saved"`
				Aliases map[string]string `json:"aliases"`
				Deleted []string          `json:"deleted"`
				Parts   []string          `json:"parts"`
			}
			if err := json.Unmarshal(stdout.Bytes(), &res); err != nil {
				t.Fatalf("result %s: %v", stdout.String(), err)
			}
			if !slices.Equal(res.Deleted, tc.deleted) {
				t.Errorf("deleted = %q, want %q", res.Deleted, tc.deleted)
			}
			if len(res.Aliases) != 0 {
				t.Errorf("aliases = %v, want none (every alias names a deleted sheet)", res.Aliases)
			}
			after, err := os.ReadFile(in)
			if err != nil {
				t.Fatal(err)
			}
			if tc.noop && (res.Saved != nil || len(res.Parts) != 0 || !bytes.Equal(before, after)) {
				t.Errorf("a no-op reports or makes a save: %s", stdout.String())
			}
		})
	}
}
