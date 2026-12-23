package pptxcli

import "github.com/jhnoel/documentdriver/internal/cli"

// instead says, of each command that other formats have and pptx has not,
// what to use for it.
var instead = map[string]string{
	"diff":     "compare what `" + cli.Spell("pptx", "read <file>") + "` shows of each document",
	"media":    "a .pptx file is a zip: its images are under ppt/media",
	"validate": "the notes of `" + cli.Spell("pptx", "read <file>") + "` say what of the file cannot be read",
}
