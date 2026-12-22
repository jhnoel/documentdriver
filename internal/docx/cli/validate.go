package docxcli

import (
	"errors"
	"io"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/integrity"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// validateCommand is the grammar and help of docx validate.
func validateCommand() *cli.Command {
	return &cli.Command{
		Name:    "validate",
		Args:    []string{"file.docx"},
		JSON:    true,
		Summary: "list every fault in the document",
		Flags: []cli.Flag{
			{Name: "against", Value: "original.docx", Help: "mark the faults the file has more of than this one as new"},
		},
		Help: `Runs on the whole file the check apply runs on its output and lists
every fault it finds, whoever made it: XML that does not parse, markup
the schema does not allow (a w:ins without w:author, w:t inside a
deletion), broken references between parts, duplicate ids, and faults
of the package. Each finding is one kind of fault in one part, with how
often it occurs and up to five places: the element's name and the byte
offset in the part where its start tag begins (for XML that does not
parse, where parsing stopped). valid is true when there are none.

With --against, each finding also says whether it is new: whether the
file has more of it than the original. That is the rule apply refuses an
edit by; validate reports old faults too, so that a document edited by
other means, such as its XML by hand, can be repaired there.

validate never writes and exits 0 whether or not the file is valid.`,
	}
}

// maxPlaces is how many places a finding lists.
const maxPlaces = 5

type place struct {
	Element string `json:"element"`
	Offset  int    `json:"offset"`
}

type finding struct {
	Part    string  `json:"part"`
	Message string  `json:"message"`
	Count   int     `json:"count"`
	At      []place `json:"at"`
	New     *bool   `json:"new,omitempty"`
}

type validateResult struct {
	Base     string    `json:"base"`
	Valid    bool      `json:"valid"`
	Findings []finding `json:"findings"`
}

// runValidate checks the named document and writes the JSON result.
func runValidate(p *cli.Parsed, stdout io.Writer) error {
	input, err := readFile(p.Args[0])
	if err != nil {
		return err
	}
	found := integrity.Check(input)
	var isNew map[integrity.Finding]bool
	if p.Has("against") {
		original, err := readFile(p.Get("against"))
		if err != nil {
			return err
		}
		isNew = map[integrity.Finding]bool{}
		for _, k := range integrity.Introduced(integrity.Check(original), found) {
			isNew[k] = true
		}
	}
	places := map[integrity.Finding][]place{}
	for _, in := range found.Instances() {
		if len(in.Nodes) == 0 || len(places[in.Finding]) == maxPlaces {
			continue
		}
		if name, off, ok := found.Where(in.Part, in.Nodes[0]); ok {
			places[in.Finding] = append(places[in.Finding], place{Element: name, Offset: off})
		}
	}
	syntax := syntaxOffsets{input: input}
	defer syntax.close() //nolint:errcheck // read only
	out := validateResult{Base: cli.Hash(input), Findings: []finding{}}
	for _, k := range found.Kinds() {
		f := finding{Part: k.Part, Message: k.Message, Count: found.Count(k), At: places[k]}
		if f.At == nil {
			f.At = []place{}
			if off, ok := syntax.of(k); ok {
				f.At = []place{{Offset: off}}
			}
		}
		if isNew != nil {
			n := isNew[k]
			f.New = &n
		}
		out.Findings = append(out.Findings, f)
	}
	out.Valid = len(out.Findings) == 0
	b, err := cli.Marshal(out)
	if err != nil {
		return err
	}
	return p.WriteResult(stdout, b)
}

// syntaxOffsets finds where parsing stops in the parts of input that do
// not parse. The package is opened once, for the first of them.
type syntaxOffsets struct {
	input  []byte
	opened bool
	pkg    *opc.Package // nil when input does not open
}

// close closes the package, if one was opened.
func (s *syntaxOffsets) close() error {
	if s.pkg == nil {
		return nil
	}
	return s.pkg.Close()
}

// of is where parsing stops in the part of a finding of XML
// that does not parse: the check words the fault as docxdriver did,
// without a position, so the part is parsed again for it.
func (s *syntaxOffsets) of(k integrity.Finding) (int, bool) {
	if k.Part == "" || len(k.Message) < 4 || k.Message[:4] != "xml:" {
		return 0, false
	}
	if !s.opened {
		s.opened = true
		if pkg, err := opc.OpenBytes(s.input, opc.DefaultLimits()); err == nil {
			s.pkg = pkg
		}
	}
	if s.pkg == nil {
		return 0, false
	}
	part, err := s.pkg.Part(k.Part)
	if err != nil {
		return 0, false
	}
	b, err := part.Bytes()
	if err != nil {
		return 0, false
	}
	var se *tree.SyntaxError
	if _, err := tree.ParseString(string(b)); errors.As(err, &se) {
		return se.Offset, true
	}
	return 0, false
}
