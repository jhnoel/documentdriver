// Package docxcli is the program's docx format: it reads, edits and
// creates Word documents (text, tables, sections, comments, tracked
// changes and equations).
// Its command line, results and errors follow the agent contract
// (docs/contract.md), through internal/cli. cmd/documentdriver is the only
// executable that carries it.
package docxcli

import (
	"io"

	"github.com/jhnoel/documentdriver/docs"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
)

// options are the read options the CLI runs with: equations as LaTeX.
func options() read.Options {
	return read.Options{Equation: math.OMMLToLaTeX}
}

// App returns the docx application, released as version.
func App(version string) *cli.App {
	opt := options()
	return &cli.App{
		Tool:    "docx",
		Alias:   "word",
		Instead: instead,
		Version: version,
		Summary: "docx reads and edits Word documents: text, tables, sections, comments,\ntracked changes and equations. It leaves everything it did not target untouched.",
		Commands: []*cli.Command{
			readCommand(), findCommand(), applyCommand(), diffCommand(), validateCommand(), xmlCommand(), createCommand(),
		},
		Handlers: map[string]cli.Handler{
			"read":     func(p *cli.Parsed, w io.Writer) error { return runRead(p, w, opt) },
			"find":     func(p *cli.Parsed, w io.Writer) error { return runFind(p, w, opt) },
			"apply":    func(p *cli.Parsed, w io.Writer) error { return runApply(p, w, opt) },
			"diff":     func(p *cli.Parsed, w io.Writer) error { return runDiff(p, w, opt) },
			"validate": func(p *cli.Parsed, w io.Writer) error { return runValidate(p, w) },
			"xml":      runXML,
			"create":   runCreate,
		},
		Topics: map[string]func() string{"ops": opsHelp, "html": htmlHelp, "schema": schemaHelp},
		Topic:  opHelp,
		Ops:    ops.OpNames,
		OpDocs: opDocs,
	}
}

// schemaHelp is `docx help schema`: the plan JSON Schema
// (docs/docx-plan.schema.json, generated from the operation table).
func schemaHelp() string { return docs.DocxPlanSchema }
