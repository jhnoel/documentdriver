// Package xlsxcli is the program's xlsx format: it reads, edits and
// creates Excel workbooks (docs/design.md, xlsx).
// Its command line, results and errors follow the agent contract
// (docs/contract.md), through internal/cli. cmd/documentdriver is the only
// executable that carries it.
package xlsxcli

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// applyCommand is the grammar and help of xlsx apply.
func applyCommand() *cli.Command {
	return &cli.Command{
		Name:    "apply",
		Args:    []string{"file.xlsx", "plan.json|-"},
		JSON:    true,
		Summary: "apply a plan of operations, all or nothing",
		Flags: []cli.Flag{
			{Name: "dry-run", Help: "do everything except write"},
			cli.OutFlag(),
			{Name: "changed", Value: "ids|full", Enum: []string{"ids", "full"}, Help: "show changed units as addresses only, or as read shows them (default)"},
			{Name: "recalc", Help: "compute formula values with LibreOffice (soffice from DD_SOFFICE or PATH) and store them"},
			{Name: "seed", Value: "n", Hidden: true},
			{Name: "clock", Value: "rfc3339", Hidden: true},
		},
		Help: applyHelp(),
	}
}

// createCommand is the grammar and help of xlsx create.
func createCommand() *cli.Command {
	return &cli.Command{
		Name:       "create",
		NoDocument: true,
		Optional:   []string{"plan.json|-"},
		JSON:       true,
		Summary:    "write a new workbook, optionally with a plan applied",
		Flags: []cli.Flag{
			{Name: "dry-run", Help: "check and write nothing"},
			cli.OutFlag(),
			{Name: "recalc", Help: "compute formula values with LibreOffice, as apply --recalc"},
		},
		Help: createHelp,
	}
}

// App returns the xlsx application, released as version.
func App(version string) *cli.App {
	return &cli.App{
		Tool:     "xlsx",
		Alias:    "excel",
		Instead:  instead,
		Version:  version,
		Summary:  "xlsx reads and edits Excel workbooks: cells, formulas, sheets, names and formats.",
		Commands: []*cli.Command{readCommand(), findCommand(), applyCommand(), createCommand()},
		Topics:   map[string]func() string{"values": valuesHelp, "ops": opsHelp, "hazards": hazardsHelp},
		Topic:    opHelp,
		Ops:      ops.OpNames,
		OpDocs:   OpDocs,
		Handlers: map[string]cli.Handler{
			"read": runRead, "find": runFind, "apply": runApply, "create": runCreate,
		},
	}
}
