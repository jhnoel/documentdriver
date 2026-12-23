package docxcli

import (
	"io"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// xmlCommand is the grammar and help of docx xml.
func xmlCommand() *cli.Command {
	return &cli.Command{
		Name:     "xml",
		XML:      true,
		Args:     []string{"file.docx"},
		Optional: []string{"part|address"},
		Summary:  "list the parts, or print the XML of a part or a paragraph",
		Help: `With the file alone, lists the package's parts as JSON: name, content
type and size in bytes. With a part's name (word/document.xml), prints
the part's bytes exactly as the file holds them. With a paragraph's
address, the id ` + cli.Spell("docx", "read") + ` shows in the main document, a header, a
footer or a note (02ADD37D), prints that paragraph's <w:p> element as
the part writes it. A paragraph whose address the file does not hold
yet prints without w14:paraId; the tool writes it on the first save.

` + cli.Spell("docx", "read") + ` is a projection of this XML: each id in its markup is a
paragraph here, so a fact read leaves out can be looked up in the XML
without unzipping the file. The output is the XML itself, not JSON;
--pretty sets each element that holds no text on a line of its own.`,
	}
}

type partEntry struct {
	Name        string `json:"name"`
	ContentType string `json:"content_type"`
	Size        int    `json:"size"`
}

// runXML lists the parts, or prints a part's or a paragraph's source XML.
func runXML(p *cli.Parsed, stdout io.Writer) error {
	input, err := readFile(p.Args[0])
	if err != nil {
		return err
	}
	pkg, err := opc.OpenBytes(input, opc.DefaultLimits())
	if err != nil {
		return &cli.Error{Code: cli.CodeInvalidDocument, Message: cli.Explain(err), Cause: err}
	}
	defer pkg.Close() //nolint:errcheck // read only
	if len(p.Args) == 1 {
		return listParts(p, pkg, input, stdout)
	}
	target := p.Args[1]
	if pkg.Has(target) {
		if !pkg.IsXML(target) {
			return cli.Errorf(cli.CodeUsage, "", "%s is not an XML part", target)
		}
		b, err := partBytes(pkg, target)
		if err != nil {
			return &cli.Error{Code: cli.CodeInvalidDocument, Message: cli.Explain(err), Cause: err}
		}
		_, err = stdout.Write(p.XML(b))
		return err
	}
	d, err := model.OpenDocument(input)
	if err != nil {
		return &cli.Error{Code: cli.CodeInvalidDocument, Message: cli.Explain(err), Cause: err}
	}
	ids := d.ParaIDs().IDs
	for _, para := range d.XML.AllParagraphs() {
		if id, ok := ids[para]; ok && id.ID == target {
			_, err := stdout.Write(p.XML(para.Bytes()))
			return err
		}
	}
	for _, sp := range view.StoryParagraphs(d) {
		if sp.ID == target {
			_, err := stdout.Write(p.XML(sp.Node.Bytes()))
			return err
		}
	}
	return &cli.Error{Code: cli.CodeNotFound, Message: target + " is neither a part nor a paragraph's address",
		Hint: "run " + cli.Spell("docx", "xml <file>") + " for the parts; " + cli.Spell("docx", "read") + " gives each paragraph's address as its id"}
}

// listParts writes the package's parts, in zip order.
func listParts(p *cli.Parsed, pkg *opc.Package, input []byte, stdout io.Writer) error {
	out := struct {
		Base  string      `json:"base"`
		Parts []partEntry `json:"parts"`
	}{Base: cli.Hash(input), Parts: []partEntry{}}
	for _, name := range pkg.Names() {
		part, err := pkg.Part(name)
		if err != nil {
			return err
		}
		// A part the content types stream gives no type, or a package
		// without the stream, has the type "".
		ct, _ := part.ContentType() //nolint:errcheck // "" is the answer
		b, err := part.Bytes()
		if err != nil {
			return &cli.Error{Code: cli.CodeInvalidDocument, Message: cli.Explain(err), Cause: err}
		}
		out.Parts = append(out.Parts, partEntry{Name: part.Name(), ContentType: ct, Size: len(b)})
	}
	b, err := cli.Marshal(out)
	if err != nil {
		return err
	}
	return p.WriteResult(stdout, b)
}

// partBytes reads one part's bytes.
func partBytes(pkg *opc.Package, name string) ([]byte, error) {
	part, err := pkg.Part(name)
	if err != nil {
		return nil, err
	}
	return part.Bytes()
}
