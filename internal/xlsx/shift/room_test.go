package shift

import (
	"errors"
	"fmt"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestApplyRoom: an edit that takes a shared group apart into more text
// than the operation has room for is refused, naming the part, on the
// edited sheet and on another; one that fits, and one without a bound, is
// made.
func TestApplyRoom(t *testing.T) {
	// rows is a shared group over B1:B50 of the formula text.
	rows := func(text string) string {
		var b strings.Builder
		for r := 1; r <= 50; r++ {
			if r == 1 {
				fmt.Fprintf(&b, `<row r="1"><c r="B1"><f t="shared" ref="B1:B50" si="0">%s</f></c></row>`, text)
				continue
			}
			fmt.Fprintf(&b, `<row r="%[1]d"><c r="B%[1]d"><f t="shared" si="0"/></c></row>`, r)
		}
		return b.String()
	}
	far := make([]string, 40)
	for i := range far {
		far[i] = fmt.Sprintf("Data!A%d", 100+i)
	}
	for _, tc := range []struct {
		name, text string
		e          formula.Edit
		part       string
	}{
		{"own", strings.ReplaceAll(strings.Join(far, "+"), "Data!", ""), formula.Edit{Sheet: "Other", Kind: formula.InsertRows, At: 110, Count: 1}, "/xl/worksheets/sheet2.xml"},
		{"another", strings.Join(far, "+"), formula.Edit{Sheet: "Data", Kind: formula.InsertRows, At: 120, Count: 1}, "/xl/worksheets/sheet2.xml"},
	} {
		for _, room := range []int64{0, 1000, 100000} {
			ws := openBook(t, xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "Data", Rows: otherRows}, {Name: "Other", Rows: rows(tc.text)}}})
			ws.SetRoom(room)
			_, err := Apply(ws, tc.e)
			var large *TooLarge
			if got := errors.As(err, &large); got != (room == 1000) || err != nil && !got {
				t.Errorf("%s, room %d: %v", tc.name, room, err)
			} else if got && (large.Part != tc.part || large.Room != room) {
				t.Errorf("%s: %+v", tc.name, large)
			}
		}
	}
}
