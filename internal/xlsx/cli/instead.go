package xlsxcli

import "github.com/jhnoel/documentdriver/internal/cli"

// instead says, of each command that other formats have and xlsx has not,
// what to use for it.
var instead = map[string]string{
	"diff":     "compare what `" + cli.Spell("xlsx", "read <file>") + "` shows of each document",
	"render":   "LibreOffice can convert the file to PDF, which shows it drawn",
	"media":    "an .xlsx file is a zip: its images are under xl/media",
	"validate": "the notes of `" + cli.Spell("xlsx", "read <file>") + "` say what of the file cannot be read",
	"xml":      "`" + cli.Spell("xlsx", "read <file> <sheet> --detail styles") + "` shows values, formulas and formats; the XML is in the parts of the file, which is a zip",
}
