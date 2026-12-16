package docxcli

import (
	"bytes"
	"io"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/apply"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// diffCommand is the grammar and help of docx diff.
func diffCommand() *cli.Command {
	return &cli.Command{
		Name:    "diff",
		Args:    []string{"file.docx", "other.docx"},
		JSON:    true,
		Summary: "show what turns one document into the other",
		Flags: []cli.Flag{
			{Name: "changed", Value: "ids|full", Enum: []string{"ids", "full"}, Help: "show changed units as addresses only, or as read shows them (default)"},
		},
		Help: `Compares two documents and prints what turns the first into the second,
in the edit result's fields: base and other (the two files' hashes),
every unit new or changed in other as ` + cli.Spell("docx", "read") + ` shows it there, the
paragraphs and comment threads of the first that other lacks (deleted),
the parts that differ (parts), and how many paragraphs, tables, sections,
comment threads and parts are the same (unchanged). Paragraphs are
matched by address: the copy apply writes keeps them, and so does Word,
so diff of a document and its edited copy lists exactly what changed.
A paragraph that only gained its address counts as unchanged. diff never
writes.`,
	}
}

// unchanged counts what a plan, or a diff, left as it was (docs/contract.md,
// section 4).
type unchanged struct {
	Paragraphs int `json:"paragraphs"`
	Tables     int `json:"tables"`
	Sections   int `json:"sections"`
	Comments   int `json:"comments"`
	Parts      int `json:"parts"`
}

// partChanges compares two packages part by part: the names of the parts
// that differ, were added or were removed, in the order of b then a, and
// the number that are the same. b nil is a and nothing changed. A part
// stored as the same zip member on both sides is the same without being
// decompressed, so a corrupt member copied through compares equal; other
// parts compare by their bytes. A part in listed (keys from opc.PartKey,
// the parts a plan says it changed) whose bytes cannot be read counts as
// differing; any other unreadable part is an error.
func partChanges(a, b []byte, listed map[string]bool) (differ []string, same int, err error) {
	pa, err := opc.OpenBytes(a, opc.DefaultLimits())
	if err != nil {
		return nil, 0, err
	}
	defer pa.Close() //nolint:errcheck // read only
	if b == nil {
		return []string{}, len(pa.Names()), nil
	}
	pb, err := opc.OpenBytes(b, opc.DefaultLimits())
	if err != nil {
		return nil, 0, err
	}
	defer pb.Close() //nolint:errcheck // read only
	differ = []string{}
	seen := map[string]bool{}
	for _, name := range pb.Names() {
		key := opc.PartKey(name)
		seen[key] = true
		eq, err := samePart(pa, pb, name)
		if err != nil && !listed[key] {
			return nil, 0, err
		}
		if eq && err == nil {
			same++
		} else {
			differ = append(differ, name)
		}
	}
	for _, name := range pa.Names() {
		if !seen[opc.PartKey(name)] {
			differ = append(differ, name)
		}
	}
	return differ, same, nil
}

// samePart reports whether part name of b exists in a with the same
// bytes: the same stored zip member, or else the same decompressed bytes.
func samePart(a, b *opc.Package, name string) (bool, error) {
	if !a.Has(name) {
		return false, nil
	}
	if stored, err := a.SameStored(b, name); err != nil || stored {
		return stored, err
	}
	pa, err := a.Part(name)
	if err != nil {
		return false, err
	}
	pb, err := b.Part(name)
	if err != nil {
		return false, err
	}
	x, err := pa.Bytes()
	if err != nil {
		return false, err
	}
	y, err := pb.Bytes()
	if err != nil {
		return false, err
	}
	return bytes.Equal(x, y), nil
}

// checkParts compares the input and the output part by part and counts
// the identical ones into kept. A part that differs but is not in listed
// (the parts the plan changed) is a broken promise: the run is refused
// with internal rather than reported as if nothing else changed.
func checkParts(input, output []byte, listed []string, kept *unchanged) error {
	keys := make(map[string]bool, len(listed))
	for _, l := range listed {
		keys[opc.PartKey(l)] = true
	}
	differ, same, err := partChanges(input, output, keys)
	if err != nil {
		return cli.Errorf(cli.CodeInternal, "", "compare the output with the input: %v", err)
	}
	for _, d := range differ {
		if !keys[opc.PartKey(d)] {
			return cli.Errorf(cli.CodeInternal, "", "part %s changed but the plan did not list it", d)
		}
	}
	kept.Parts = same
	return nil
}

type diffResult struct {
	Base      string    `json:"base"`
	Other     string    `json:"other"`
	Changed   []any     `json:"changed"`
	Deleted   []string  `json:"deleted"`
	Parts     []string  `json:"parts"`
	Unchanged unchanged `json:"unchanged"`
}

// openForDiff reads and models one of diff's two documents. A file that
// does not open is invalid_document in opc's words (cli.Explain), as
// read and apply give it (rule R7): never the internal error chain or
// the file's path.
func openForDiff(path string) ([]byte, *model.Document, error) {
	b, err := readFile(path)
	if err != nil {
		return nil, nil, err
	}
	d, err := model.OpenDocument(b)
	if err != nil {
		return nil, nil, &cli.Error{Code: cli.CodeInvalidDocument, Message: cli.Explain(err), Cause: err}
	}
	return b, d, nil
}

// runDiff compares the two named documents and writes the JSON result.
func runDiff(p *cli.Parsed, stdout io.Writer, ropt read.Options) error {
	a, da, err := openForDiff(p.Args[0])
	if err != nil {
		return err
	}
	b, db, err := openForDiff(p.Args[1])
	if err != nil {
		return err
	}
	out := diffResult{Base: cli.Hash(a), Other: cli.Hash(b)}
	paras, gone, err := apply.Compare(da, db)
	if err != nil {
		return err
	}
	markup, err := view.AffectedMarkup(db, paras, view.Options{Equation: ropt.Equation})
	if err != nil {
		return err
	}
	out.Unchanged.Paragraphs = apply.ParagraphCount(db) - len(paras)
	var kept apply.Kept
	out.Changed, out.Deleted = apply.UnitChanges(read.Units(da), read.Units(db), paras, gone, markup, p.Get("changed") == "ids", nil, &kept)
	out.Unchanged.Tables, out.Unchanged.Sections, out.Unchanged.Comments = kept.Tables, kept.Sections, kept.Comments
	if out.Parts, out.Unchanged.Parts, err = partChanges(a, b, nil); err != nil {
		return cli.Errorf(cli.CodeInvalidDocument, "", "%v", err)
	}
	bs, err := cli.Marshal(out)
	if err != nil {
		return err
	}
	return p.WriteResult(stdout, bs)
}
