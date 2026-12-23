package docxcli

import "github.com/jhnoel/documentdriver/internal/cli"

// instead says, of each command that other formats have and docx has not,
// what to use for it.
var instead = map[string]string{
	"media":  "`" + cli.Spell("docx", "read <file> --kind assets") + "` lists the images and their parts in the file, which is a zip",
	"render": "LibreOffice can convert the file to PDF, which shows it drawn",
}
