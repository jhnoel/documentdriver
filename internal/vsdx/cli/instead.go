package vsdxcli

import "github.com/jhnoel/documentdriver/internal/cli"

// instead says, of each command that other formats have and vsdx has not,
// what to use for it.
var instead = map[string]string{
	"diff":     "compare what `" + cli.Spell("vsdx", "read <file>") + "` shows of each document",
	"validate": "the notes of `" + cli.Spell("vsdx", "read <file>") + "` say what of the file cannot be read",
}
