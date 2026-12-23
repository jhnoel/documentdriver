// Package pptxcli is the program's pptx format: it reads and edits the
// diagrams in PowerPoint decks as native, editable DrawingML objects.
// Its command line, results and errors follow the agent contract
// (docs/contract.md), through internal/cli. cmd/documentdriver is the only
// executable that carries it.
package pptxcli

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/pptx/ops"
)

// App returns the pptx application, released as version.
func App(version string) *cli.App {
	return &cli.App{
		Tool:    "pptx",
		Alias:   "powerpoint",
		Instead: instead,
		Version: version,
		Summary: "pptx reads and edits the objects on PowerPoint slides: shapes, connectors,\ngroups, pictures and their text. It leaves everything it did not target untouched.",
		Commands: []*cli.Command{
			readCommand(), findCommand(), applyCommand(), xmlCommand(), renderCommand(),
		},
		Handlers: map[string]cli.Handler{
			"read": runRead, "find": runFind, "apply": runApply, "xml": runXML, "render": runRender,
		},
		Topics: map[string]func() string{"ops": opsHelp, "html": htmlHelp},
		Topic:  opHelp,
		Ops:    ops.OpNames,
		OpDocs: opDocs,
		Debug:  runDebug,
	}
}
