package docxcli

import (
	"io"
	"os"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/read"
)

var views = []string{"markup", "final", "original"}

// readCommand is the grammar and help of docx read.
func readCommand() *cli.Command {
	return &cli.Command{
		Name:    "read",
		Args:    []string{"file.docx"},
		JSON:    true,
		Summary: "show the document, or one kind of thing in it",
		Flags: []cli.Flag{
			{Name: "kind", Value: "kind", Enum: read.Kinds, Help: "what to list (default document)"},
			{Name: "view", Value: "view", Enum: views, Help: "the text with tracked changes shown (markup, the default), accepted (final) or rejected (original)"},
			{Name: "plain", Help: "print the markup alone, not JSON"},
		},
		Help: `Prints the document as JSON: markup (HTML, with each paragraph's address
in its id), and the tables, sections, styles, equations and comments the
markup refers to. --kind lists one kind of thing instead: comments,
revisions, bookmarks, styles or assets. Every result starts with base,
the file's hash, and has notes: the parts that could not be read. Read
never writes.

A text box's paragraphs are in an <aside data-box> after the section (or
the header, footer or note) that holds it, each with its id. data-box is
the placeholder of the drawing.

selections.paragraphs lists [at, selectable_text] pairs: the body's in document order,
then those of text boxes, headers, footers, footnotes and endnotes, in find's order.
sections carries page layout. A story with explicit=false is inherited.
same_as_row points to an earlier row layout in this table (1-based).
Each row retains its own text and addresses in markup.
A cell's properties are inline or a zero-based index into cell_properties.
HTML retains direct formatting and names paragraph and character styles
with data-style. --kind styles lists their resolved CSS.

read is a projection of the package's XML. Each paragraph's id is its
address in the XML: ` + cli.Spell("docx", "xml <file> <id>") + ` prints that <w:p> as the file
holds it, and ` + cli.Spell("docx", "xml <file>") + ` lists the parts.`,
	}
}

// findCommand is the grammar and help of docx find.
func findCommand() *cli.Command {
	return &cli.Command{
		Name:    "find",
		Args:    []string{"file.docx", "query"},
		ArgHint: "the query is the text to look for: `" + cli.Spell("docx", "find <file> <text>") + "`",
		JSON:    true,
		Summary: "list the paragraphs whose text contains the query",
		Flags: []cli.Flag{
			{Name: "ignore-case", Help: "match letters of either case"},
			{Name: "view", Value: "view", Enum: views, Help: "the text to search (default markup)"},
			{Name: "plain", Help: "print a line per match instead of JSON: id, tab, text (\\\\, \\t, \\n and \\r escaped)"},
		},
		Help: `Prints {"base", "matches", "notes"}: one entry per paragraph whose text
contains the query, with its address (id), its text in the view and, only when different,
selectable_text. Use selectable_text when present (even if empty), otherwise
text, for select. The empty query matches
every paragraph. Body matches come first, then those of its text boxes,
then headers and footers, then footnotes and endnotes; those have "story"
(text_box, header, footer, footnote, endnote) and no index.`,
	}
}

// readFile reads the document at the path the caller gave.
func readFile(path string) ([]byte, error) {
	b, err := os.ReadFile(path) //nolint:gosec // G304: the document is the file the caller named
	if err != nil {
		return nil, cli.Errorf(cli.CodeIO, "", "read the document: %v", err)
	}
	return b, nil
}

// writeResult encodes a read result as JSON and writes it to stdout.
func writeResult(p *cli.Parsed, stdout io.Writer, res read.Result) error {
	out, err := read.EncodeResult(res, p.Has("pretty"))
	if err != nil {
		return err
	}
	if _, err := io.WriteString(p.Result(stdout), out+"\n"); err != nil {
		return cli.Errorf(cli.CodeIO, "", "write the result: %v", err)
	}
	return nil
}

// checkPlain refuses --plain with a flag that shapes the JSON it replaces.
func checkPlain(p *cli.Parsed) error {
	if p.Has("plain") && p.Has("pretty") {
		return cli.Errorf(cli.CodeUsage, "--plain", "--plain does not go with --pretty: its output is not JSON")
	}
	return nil
}

// writePlain writes the text --plain prints.
func writePlain(stdout io.Writer, text string) error {
	if _, err := io.WriteString(stdout, text); err != nil {
		return cli.Errorf(cli.CodeIO, "", "write the result: %v", err)
	}
	return nil
}

// plainEscapes keeps a text on one line of find --plain: a backslash, a
// tab and the line ends are written as in a JSON string.
var plainEscapes = strings.NewReplacer("\\", `\\`, "\t", `\t`, "\n", `\n`, "\r", `\r`)

// runRead reads the named document and writes its JSON result.
func runRead(p *cli.Parsed, stdout io.Writer, opt read.Options) error {
	if err := checkPlain(p); err != nil {
		return err
	}
	input, err := readFile(p.Args[0])
	if err != nil {
		return err
	}
	kind := "document"
	if p.Has("kind") {
		kind = p.Get("kind")
	}
	if p.Has("plain") && kind != "document" {
		return cli.Errorf(cli.CodeUsage, "--plain", "--plain goes with --kind document")
	}
	if p.Has("view") && kind != "document" {
		return cli.Errorf(cli.CodeUsage, "--view", "--view goes with --kind document")
	}
	res, err := read.Read(input, kind, p.Get("view"), opt)
	if err != nil {
		return err
	}
	if markup, ok := res.Value["markup"].(string); ok && p.Has("plain") {
		return writePlain(stdout, markup+"\n")
	}
	return writeResult(p, stdout, res)
}

// plainMatches are find's matches as --plain prints them: a line each, its
// id (empty when the paragraph has none), a tab and its text.
func plainMatches(res read.Result) string {
	var b strings.Builder
	matches, _ := res.Value["matches"].([]any) //nolint:errcheck // no matches print nothing
	for _, m := range matches {
		entry, _ := m.(read.Object)       //nolint:errcheck // find's entries are objects
		id, _ := entry["id"].(string)     //nolint:errcheck // absent when read shows no id
		text, _ := entry["text"].(string) //nolint:errcheck // every entry has a text
		b.WriteString(id + "\t" + plainEscapes.Replace(text) + "\n")
	}
	return b.String()
}

// runFind searches the named document for paragraphs containing the query
// and writes them as JSON, or as lines with --plain.
func runFind(p *cli.Parsed, stdout io.Writer, opt read.Options) error {
	if err := checkPlain(p); err != nil {
		return err
	}
	input, err := readFile(p.Args[0])
	if err != nil {
		return err
	}
	view := "markup"
	if p.Has("view") {
		view = p.Get("view")
	}
	res, err := read.Find(input, p.Args[1], p.Has("ignore-case"), view, opt)
	if err != nil {
		return err
	}
	if p.Has("plain") {
		return writePlain(stdout, plainMatches(res))
	}
	return writeResult(p, stdout, res)
}
