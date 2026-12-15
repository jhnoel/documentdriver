package apply

import (
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// cellParagraph matches the first paragraph of a table cell in read's
// markup.
var cellParagraph = regexp.MustCompile(`<td[^>]*>\n<p id="([0-9A-F]{8})"`)

// changedSize is what TestChangedCellCorpus measured on one document.
type changedSize struct {
	Read, Changed, Entries int
	Refused                string
}

// TestChangedCellCorpus (DOCX_CORPUS): on every corpus document whose
// markup has a table cell paragraph, a one-character text.insert in the
// first one lists exactly that paragraph in changed, with markup that is
// not a table and that read shows; it logs the size of changed against
// read's markup.
func TestChangedCellCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "tables", dir, func(b []byte) bool {
		d, err := model.OpenDocument(b)
		return err == nil && strings.Contains(string(d.XML.Doc.Root().Bytes()), "<w:tc>")
	})
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *changedSize) {
		m := readMarkup(t, f.Path)
		g := cellParagraph.FindStringSubmatch(m)
		if g == nil {
			return
		}
		id := g[1]
		path := laws.Private(t, f.Path)
		r, err := runText(path, opsText(t, path, laws.Direct, `[{"op":"text.insert","at":"`+id+`","position":"after","with":"x"}]`), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected {
			o.Refused = r.Diagnostic.Code + " " + r.Diagnostic.Path
			return
		}
		o.Read, o.Entries = len(m), len(r.Changed)
		for _, c := range r.Changed {
			o.Changed += len(r.Markup[c])
		}
		if !slices.Equal(r.Changed, []string{id}) {
			t.Errorf("changed %v, want [%s]", r.Changed, id)
		}
		if h := r.Markup[id]; strings.HasPrefix(h, "<table") || !strings.Contains(h, `id="`+id+`"`) {
			t.Errorf("changed markup of %s is not its block:\n%.300s", id, h)
		}
	})
	files, read, changed := 0, 0, 0
	refused := map[string]int{}
	for _, r := range results {
		v := r.Value
		if v.Refused != "" {
			refused[v.Refused]++
		}
		if v.Entries == 0 {
			continue
		}
		files++
		read += v.Read
		changed += v.Changed
		if base := filepath.Base(r.Path); base == "fdo78420.docx" || base == "tdf102466.docx" {
			t.Logf("%s: read markup %d bytes, changed %d bytes in %d entries", base, v.Read, v.Changed, v.Entries)
		}
	}
	t.Logf("%d documents with a cell paragraph edited: read markup %d bytes in all, changed %d bytes in all", files, read, changed)
	for _, k := range slices.Sorted(maps.Keys(refused)) {
		t.Logf("  %4d refused %s", refused[k], k)
	}
	if !corpustest.Sharded() && files == 0 {
		t.Error("no corpus document had a cell paragraph edited")
	}
}
