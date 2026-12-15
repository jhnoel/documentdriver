package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// unlexedBook has sheet S with the malformed formula "#N/D1" in B2
// (it lexes as "#", N, "/", D1; no error constant) and sheet T, whose
// A1 names S in a formula that does not lex.
func unlexedBook(other string) xlsxtest.Book {
	return xlsxtest.Book{Sheets: []xlsxtest.Sheet{
		{Name: "S", Rows: `<row r="2"><c r="B2"><f>#N/D1</f></c></row>`},
		{Name: "T", Rows: `<row r="1"><c r="A1"><f>` + other + `</f></c></row>`},
	}}
}

// TestStructuralUnlexed (ruling C2): a formula the shift must rewrite
// that does not lex is unreadable_target at "at" (ops[n].at in the
// result), its detail naming the cell and the formula text; a shift
// that touches none of its references applies.
func TestStructuralUnlexed(t *testing.T) {
	xlsxtest.Skip(t, func() {
		r := runOps(t, unlexedBook("1"), &ops.ColumnInsert{At: ops.AtCols("S!D:D"), Position: ops.Before, Count: ops.Ptr(34)})
		r.refused(0, cli.CodeUnreadableTarget, "at")
		if rej := r.err.(*ops.Rejection); !strings.Contains(rej.Detail, "S!B2") || !strings.Contains(rej.Detail, "#N/D1") {
			t.Errorf("detail %q does not name S!B2 and #N/D1", rej.Detail)
		}
		runOps(t, unlexedBook("1"), &ops.ColumnInsert{At: ops.AtCols("T!D:D"), Position: ops.Before, Count: ops.Ptr(34)}).ok()
		// Another sheet's formula that does not lex and names S.
		r = runOps(t, unlexedBook("S!A2&amp;?"), &ops.RowInsert{At: ops.AtRows("S!1:1"), Position: ops.Before})
		r.refused(0, cli.CodeUnreadableTarget, "at")
		if rej := r.err.(*ops.Rejection); !strings.Contains(rej.Detail, "T!A1") || !strings.Contains(rej.Detail, "S!A2&?") {
			t.Errorf("detail %q does not name T!A1 and its formula", rej.Detail)
		}
	})
}

// TestStructuralFormattingPastEdge (ruling C7, shift side): an insert
// drops formatting alone that it pushes past the last row or column,
// style-only cells included, and refuses a cell holding a value. The
// deleted listing is T21's.
func TestStructuralFormattingPastEdge(t *testing.T) {
	xlsxtest.Skip(t, func() {
		book := func(head, rows string) xlsxtest.Book {
			return xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S", Head: head, Rows: rows}}}
		}
		insG := &ops.ColumnInsert{At: ops.AtCols("S!G:G"), Position: ops.Before}
		r := runOps(t, book(`<cols><col min="5" max="16384" width="9" customWidth="1"/></cols>`, `<row r="1"><c r="A1"><v>1</v></c></row>`), insG).ok()
		if x := r.sheet(1); !strings.Contains(x, `<col min="5" max="16384" width="9" customWidth="1"/>`) {
			t.Errorf("a run across the point to the edge: %s", x)
		}
		r = runOps(t, book(`<cols><col min="1" max="1" width="5" customWidth="1"/><col min="16384" max="16384" width="30" customWidth="1"/></cols>`, `<row r="1"><c r="A1"><v>1</v></c></row>`), insG).ok()
		if x := r.sheet(1); strings.Contains(x, `16384`) {
			t.Errorf("a run at the last column was kept: %s", x)
		}
		r = runOps(t, book("", `<row r="1"><c r="A1"><v>1</v></c></row><row r="1048576" ht="30" customHeight="1"/>`), &ops.RowInsert{At: ops.AtRows("S!5:5"), Position: ops.Before}).ok()
		if x := r.sheet(1); strings.Contains(x, `1048576`) {
			t.Errorf("an empty formatted last row was kept: %s", x)
		}
		r = runOps(t, book("", `<row r="1"><c r="A1"><v>1</v></c><c r="XFD1" s="1"/></row>`), insG).ok()
		if x := r.sheet(1); strings.Contains(x, `XFD1`) || !strings.Contains(x, `<c r="A1"><v>1</v></c>`) {
			t.Errorf("a style-only cell at XFD: %s", x)
		}
		runOps(t, book("", `<row r="1"><c r="XFD1"><v>1</v></c></row>`), insG).refused(0, cli.CodeOperationFailed, "at")
	})
}
