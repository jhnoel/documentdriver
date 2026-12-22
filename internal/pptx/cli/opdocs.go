package pptxcli

import "github.com/jhnoel/documentdriver/internal/cli"

// OpDocs returns the reference of every operation `pptx help ops`
// lists, as help prints it: the facts tools/pysdkgen generates the
// Python package's plan builder from.
func OpDocs() []cli.OpDoc { return opDocs() }
