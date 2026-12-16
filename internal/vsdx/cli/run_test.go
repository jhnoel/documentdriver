package vsdxcli

import (
	"io"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// version is the release the tests run the program as.
const version = "1.2.3"

// run runs the program with the vsdx format named, as `documentdriver vsdx
// <args>` does.
func run(args []string, stdout, stderr io.Writer) int {
	p := cli.Program{Apps: []*cli.App{App(version)}}
	return p.Run(append([]string{"vsdx"}, args...), stdout, stderr)
}
