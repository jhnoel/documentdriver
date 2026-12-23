package vsdxcli

import (
	"bytes"
	"io"
	"os"
	"path/filepath"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
)

// mediaCommand is the grammar and help of vsdx media.
func mediaCommand() *cli.Command {
	return &cli.Command{
		Name:    "media",
		Args:    []string{"drawing.vsdx", "address"},
		ArgHint: "`" + cli.Spell("vsdx", "read <file> <pageN>") + "` shows the address of each object of a page",
		JSON:    true,
		Summary: "write the bytes of one image to a file",
		Flags:   []cli.Flag{cli.RequiredOutFlag()},
		Help: `Writes the bytes of one image to the file named by -o (required) and
prints {"base", "saved", "image", "type", "bytes", "sha256", "px"}.
address is a picture (page0/s5) or a media part as read shows it in
image (/visio/media/image1.png); anything else is not_found. It is the
only way vsdx gives out image bytes: read never inlines them. It
writes only -o (docs/contract.md, sections 1 and 5).`,
	}
}

// runMedia is the media handler: a failed extraction leaves no partial
// file (saveMedia).
func runMedia(p *cli.Parsed, stdout io.Writer) error {
	out := p.Get("out")
	if out == "" {
		return cli.Errorf(cli.CodeUsage, "-o", "media needs -o, the file to write")
	}
	input, err := readInput(p.Args[0])
	if err != nil {
		return err
	}
	res, err := saveMedia(out, func(w io.Writer) (*read.MediaResult, error) {
		return read.Media(input, cli.Hash(input), p.Args[1], w)
	})
	if err != nil {
		return err
	}
	res.Saved = out
	j, err := cli.Marshal(res)
	if err != nil {
		return err
	}
	return p.WriteResult(stdout, j)
}

// saveMedia streams what extract writes into a temporary file next to
// out, renamed into place once complete. A device or a pipe is not
// replaced: it gets the bytes once extract has given all of them.
func saveMedia(out string, extract func(io.Writer) (*read.MediaResult, error)) (*read.MediaResult, error) {
	if opc.WritesInto(out) {
		var buf bytes.Buffer
		res, err := extract(&buf)
		if err != nil {
			return nil, cli.Wrap(cli.CodeInvalidDocument, "", err)
		}
		if err := opc.WriteFile(out, buf.Bytes(), 0o600); err != nil {
			return nil, cli.Wrap(cli.CodeIO, "-o", err)
		}
		return res, nil
	}
	tmp, err := os.CreateTemp(filepath.Dir(out), ".vsdx-media-*")
	if err != nil {
		return nil, cli.Errorf(cli.CodeIO, "-o", "write the image: %v", err)
	}
	defer os.Remove(tmp.Name())
	res, err := extract(tmp)
	if cerr := tmp.Close(); err == nil && cerr != nil {
		err = cli.Errorf(cli.CodeIO, "-o", "write the image: %v", cerr)
	}
	if err != nil {
		return nil, cli.Wrap(cli.CodeInvalidDocument, "", err)
	}
	if err := os.Rename(tmp.Name(), out); err != nil {
		return nil, cli.Errorf(cli.CodeIO, "-o", "write the image: %v", err)
	}
	return res, nil
}
