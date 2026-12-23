package docxcli

import (
	"errors"
	"io"
	"os"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// createCommand is the grammar and help of docx create.
func createCommand() *cli.Command {
	return &cli.Command{
		Name:       "create",
		NoDocument: true,
		Args:       []string{"doc.html|-"},
		JSON:       true,
		Summary:    "make a new document from HTML",
		Flags: []cli.Flag{
			cli.OutFlag(),
			{Name: "dry-run", Help: "check the HTML and write nothing"},
		},
		Help: `Makes a new Word document whose body is the HTML (a file, or - for
stdin) and writes it to the file named by -o, which is required unless
--dry-run. The HTML is the dialect ` + cli.Spell("docx", "read") + ` shows (` + cli.Spell("docx", "help html") + `). The
result names the file and its hash: {"dry_run", "saved", "new_base"};
use new_base as the base of a plan on the new document.

` + create.Scope(),
	}
}

// runCreate builds a new document from HTML and writes the JSON result.
func runCreate(p *cli.Parsed, stdout io.Writer) error {
	out, dry := p.Get("out"), p.Has("dry-run")
	if out == "" && !dry {
		return cli.Errorf(cli.CodeUsage, "--out", "create needs -o, the document to write")
	}
	var html []byte
	var err error
	if p.Args[0] == "-" {
		html, err = io.ReadAll(os.Stdin)
	} else {
		html, err = os.ReadFile(p.Args[0]) //nolint:gosec // G304: the HTML is the file the caller named
	}
	if err != nil {
		return cli.Errorf(cli.CodeIO, "", "read the HTML: %v", err)
	}
	doc, err := create.Build(string(html))
	if err != nil {
		if refused, ok := errors.AsType[*create.Error](err); ok {
			return &cli.Error{Code: refused.Code, Path: refused.Path, Message: refused.Msg, Cause: err}
		}
		if several, ok := errors.AsType[create.Errors](err); ok {
			var out cli.Errors
			for _, e := range several {
				out = append(out, &cli.Error{Code: e.Code, Path: e.Path, Message: e.Msg, Cause: e})
			}
			return out
		}
		if errors.Is(err, opc.ErrLimit) {
			return cli.Wrap(cli.CodeInvalidDocument, "", err)
		}
		return err
	}
	result := struct {
		DryRun  bool   `json:"dry_run"`
		Saved   string `json:"saved,omitempty"`
		NewBase string `json:"new_base,omitempty"`
	}{DryRun: dry}
	if !dry {
		if err := opc.WriteFile(out, doc, 0o644); err != nil {
			return cli.Wrap(cli.CodeIO, "--out", err)
		}
		result.Saved, result.NewBase = out, cli.Hash(doc)
	}
	b, err := cli.Marshal(result)
	if err != nil {
		return err
	}
	return p.WriteResult(stdout, b)
}
