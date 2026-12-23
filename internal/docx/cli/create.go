package docxcli

import (
	"errors"
	"io"
	"os"
	"strconv"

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
result names the file and its hash, the base of a plan on the new
document, and counts its body: {"dry_run", "saved", "new_base",
"contents": {"paragraphs", "tables", "figures"}}, tables by address.

` + create.Scope(),
	}
}

// createContents is what create says of the new document's body: how many
// paragraphs and pictures it has, and its tables by address.
type createContents struct {
	Paragraphs int      `json:"paragraphs"`
	Tables     []string `json:"tables"`
	Figures    int      `json:"figures"`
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
	doc, written, err := create.BuildCounted(string(html))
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
		DryRun   bool           `json:"dry_run"`
		Saved    string         `json:"saved,omitempty"`
		NewBase  string         `json:"new_base,omitempty"`
		Contents createContents `json:"contents"`
	}{DryRun: dry, Contents: createContents{Paragraphs: written.Paragraphs, Tables: []string{}, Figures: written.Figures}}
	for i := range written.Tables {
		result.Contents.Tables = append(result.Contents.Tables, "table:"+strconv.Itoa(i+1))
	}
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
