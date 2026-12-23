package pptxcli

import (
	"io"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
)

// findCommand is the grammar and help of pptx find.
func findCommand() *cli.Command {
	return &cli.Command{
		Name:    "find",
		Args:    []string{"deck.pptx", "query"},
		ArgHint: "the query is the text to look for: `" + cli.Spell("pptx", "find <file> <text>") + "`",
		JSON:    true,
		Summary: "list the shapes, table cells and speaker notes whose text contains the query",
		Flags: []cli.Flag{
			{Name: "ignore-case", Help: "match letters of either case (simple Unicode case folding)"},
			{Name: "slide", Value: "slideN", Help: "search one slide (default every slide, in presentation order)"},
			{Name: "limit", Value: "n", Help: "at most n matches (default 10000; 0 is no limit)"},
		},
		Help: `Prints {"base", "matches", "notes"}: one entry per text that contains the
query, as {"at", "text"}. text.replace at that address takes the query, spelled
as text shows it, as select. After "Q3 plan" is found at slide3/s17:
  {"ops": [{"op": "text.replace", "at": "slide3/s17", "select": "Q3 plan", "with": "Q4 plan"}]}
A match with not_replaceable is one text.replace refuses, and why: it touches a
field, an equation, a line_break, a paragraph_break or alternate_content, or is
in speaker_notes, at the slide (slide.set_speaker_notes writes those). A cut
search has truncated.after, the last match returned.`,
	}
}

// findLimit reads --limit: model.DefaultLimit when absent, 0 for none; a
// usage error unless it is a decimal integer from 0 to 1<<31-1 without sign
// or spaces, as in the other formats.
func findLimit(p *cli.Parsed) (int, error) {
	if !p.Has("limit") {
		return model.DefaultLimit, nil
	}
	const most = 1<<31 - 1
	if s := p.Get("limit"); ascii.Digits(s) {
		if n, err := strconv.ParseUint(s, 10, 32); err == nil && n <= most {
			return int(n), nil
		}
	}
	return 0, cli.Errorf(cli.CodeUsage, "--limit", "--limit must be a decimal integer from 0 to %d", most)
}

// runFind searches the deck, or the slide --slide names, and writes JSON.
func runFind(p *cli.Parsed, stdout io.Writer) error {
	limit, err := findLimit(p)
	if err != nil {
		return err
	}
	pkg, d, base, err := openDeck(p.Args[0])
	if err != nil {
		return err
	}
	defer pkg.Close()
	req := model.FindRequest{Query: p.Args[1], IgnoreCase: p.Has("ignore-case"), Limit: limit}
	var res *model.FindResult
	if p.Has("slide") {
		s, err := readSlide(d, p.Get("slide"), "--slide")
		if err != nil {
			return err
		}
		res = d.FindIn(s, base, req)
	} else {
		res = d.Find(base, req)
	}
	out, err := cli.Marshal(res)
	if err != nil {
		return err
	}
	return p.WriteResult(stdout, out)
}
