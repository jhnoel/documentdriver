package read

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// Exist is the hint of a command line that names no sheet, or none there
// is: the sheets of the workbook input. It is "" for one that cannot be
// read.
func Exist(input []byte) string {
	b, err := openBook(input, Options{})
	if err != nil {
		return ""
	}
	defer b.Close()
	ids := make([]string, len(b.Sheets))
	for i := range b.Sheets {
		ids[i] = model.SheetID(b.Sheets[i].Name)
	}
	return cli.Exist("sheets", ids)
}
