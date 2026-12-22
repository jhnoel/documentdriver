package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestSheetDuplicateSharedSettings: relationships that target one
// printer settings part target its one copy in the copied sheet.
func TestSheetDuplicateSharedSettings(t *testing.T) {
	xlsxtest.Skip(t, func() {
		book := dupBook()
		for _, target := range []string{"../printerSettings/printerSettings1.bin", "/xl/PrinterSettings/printerSettings1.bin", "../printerSettings/none.bin"} {
			id := string(rune('a' + len(book.Sheets[0].Rels)))
			book.Sheets[0].Rels = append(book.Sheets[0].Rels, `<Relationship Id="`+id+`" Type="`+ctypes.RelPrinterSettings+`" Target="`+target+`"/>`)
		}
		r := runOps(t, book, &ops.SheetDuplicate{At: ops.AtSheet("sheet:Budget"), Name: "Copy"}).ok()
		rels := r.part("/xl/worksheets/_rels/sheet4.xml.rels")
		if n := strings.Count(rels, `Target="../printerSettings/printerSettings2.bin"`); n != 3 || !strings.Contains(rels, "none.bin") {
			t.Errorf("copy's relationships: %s", rels)
		}
		if r.ws.Package().Has("/xl/printerSettings/printerSettings3.bin") {
			t.Error("the part was copied more than once")
		}
	})
}
