// Package vsdxcli is the program's vsdx format: it reads, edits and
// creates Microsoft Visio drawings (docs/vsdx-design.md).
// Its command line, results and errors follow the agent contract
// (docs/contract.md), through internal/cli. cmd/documentdriver is the only
// executable that carries it.
package vsdxcli

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
)

// App returns the vsdx application, released as version.
func App(version string) *cli.App {
	return &cli.App{
		Tool:     "vsdx",
		Alias:    "visio",
		Instead:  instead,
		Version:  version,
		Summary:  "vsdx reads, edits and creates Visio drawings: pages, shapes, connectors, groups, shape data and their text; its command line, results and errors follow docs/contract.md.",
		Commands: []*cli.Command{readCommand(), findCommand(), xmlCommand(), mediaCommand(), applyCommand(), createCommand(), renderCommand()},
		Topics:   map[string]func() string{"ops": opsHelp, "html": htmlHelp, "fonts": fontsHelp},
		Topic:    opHelp,
		Ops:      ops.OpNames,
		OpDocs:   opDocs,
		Handlers: map[string]cli.Handler{
			"read": runRead, "find": runFind, "xml": runXML, "media": runMedia, "apply": runApply, "create": runCreate, "render": runRender,
		},
	}
}
