// Command documentdriver reads, edits and creates Word, PowerPoint,
// Excel and Visio documents: documentdriver [<format>] <command>
// [arguments]. It is the module's one executable: the four formats'
// applications (internal/<format>/cli) behind internal/cli's dispatch.
// Its command line, results and errors follow the agent contract
// (docs/contract.md).
package main

import (
	"errors"
	"io/fs"
	"os"
	"runtime/debug"

	"github.com/jhnoel/documentdriver/internal/cli"
	docxcli "github.com/jhnoel/documentdriver/internal/docx/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	pptxcli "github.com/jhnoel/documentdriver/internal/pptx/cli"
	vsdxcli "github.com/jhnoel/documentdriver/internal/vsdx/cli"
	xlsxcli "github.com/jhnoel/documentdriver/internal/xlsx/cli"
)

// version is the release this binary is built as. A release build sets it
// with -ldflags "-X main.version=..." (tools/release); a plain build is
// 0.0.0.
var version = "0.0.0"

// gcPercent is the GC target the program runs with unless GOGC is set: a
// command's heap is one or two parsed parts that live to its end, so
// collecting at half the default growth keeps peak RSS about 15% lower
// (docx apply at 20,000 paragraphs: 346 MB -> 289 MB, for about 4% more
// time; pptx read of a 5,000-shape slide: 63 MB -> 53 MB, time within
// noise). The program runs beside many parallel agents, so memory
// outranks a few percent of time. docs/design.md (Scaling and memory
// budget) has the measurements.
const gcPercent = 50

// main runs the program and exits with its code.
func main() {
	if _, set := os.LookupEnv("GOGC"); !set {
		debug.SetGCPercent(gcPercent)
	}
	os.Exit(program().Run(os.Args[1:], os.Stdout, os.Stderr))
}

// program returns the program: its four formats and how a document's
// format is recognised.
func program() *cli.Program {
	return &cli.Program{
		Apps:      []*cli.App{docxcli.App(version), pptxcli.App(version), xlsxcli.App(version), vsdxcli.App(version)},
		Recognise: recognise,
	}
}

// recognise is opc.Recognise with its failures as the contract's errors:
// a file that cannot be read is io, one that is not a usable package is
// invalid_document, as every format gives it, and a usable one whose
// format cannot be stated is usage, because the remedy is on the command
// line.
func recognise(path string) (string, error) {
	format, err := opc.Recognise(path)
	if err == nil {
		return format, nil
	}
	if _, ok := errors.AsType[*fs.PathError](err); ok {
		return "", cli.Errorf(cli.CodeIO, "", "read the document: %v", err)
	}
	if _, ok := errors.AsType[*opc.UnrecognisedError](err); ok {
		return "", cli.Wrap(cli.CodeUsage, "", err)
	}
	return "", cli.Wrap(cli.CodeInvalidDocument, "", err)
}
