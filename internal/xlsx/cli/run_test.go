package xlsxcli

import (
	"io"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// version is the release the tests run the program as.
const version = "1.2.3"

// run runs the program with the xlsx format named, as `documentdriver xlsx
// <args>` does.
func run(args []string, stdout, stderr io.Writer) int {
	p := cli.Program{Apps: []*cli.App{App(version)}}
	return p.Run(append([]string{"xlsx"}, args...), stdout, stderr)
}
