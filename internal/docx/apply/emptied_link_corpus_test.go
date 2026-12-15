package apply

import (
	"html"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// emptiedLinkFiles is how many corpus files with a link in the body the
// emptied-link sweep reads, and emptiedLinksPerFile how many links of
// each it empties.
const (
	emptiedLinkFiles    = 60
	emptiedLinksPerFile = 10
)

// plainLink matches a link of read's markup whose content is plain text.
var plainLink = regexp.MustCompile(`<a href="[^"]*">([^<]+)</a>`)

// emptiedLinkOutcome counts what emptying links did in one file.
type emptiedLinkOutcome struct {
	// Tried: links emptied (one plan each). Refused: plans refused in
	// either mode. Leftover: empty w:hyperlink elements an output has
	// beyond its input's (direct, then track then accept). Differ: links
	// whose paragraph reads differently in direct mode than after track
	// then accept.
	Tried, Refused, Differ int
	Leftover               [2]int
	Notes                  []string
}

// TestEmptiedLinkCorpus empties the text of up to emptiedLinksPerFile
// plain-text links of each of the first emptiedLinkFiles corpus files
// that have one, through text.replace with "" (one plan per link), in
// direct mode and in track mode followed by revision.accept all, and
// counts the empty w:hyperlink elements the outputs have beyond their
// input (rulings B8: none) and the links whose paragraph reads
// differently in the two (R9: none). Needs DOCX_CORPUS.
func TestEmptiedLinkCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "body links", dir, func(b []byte) bool {
		d, err := model.OpenDocument(b)
		return err == nil && strings.Contains(string(d.XML.Doc.Root().Bytes()), "<w:hyperlink ")
	})
	paths = paths[:min(len(paths), emptiedLinkFiles)]
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *emptiedLinkOutcome) {
		before := len(emptyLink.FindAllString(mainXML(t, f.Path), -1))
		ids, els := paragraphElements(readMarkup(t, f.Path))
		for _, id := range ids {
			for _, m := range plainLink.FindAllStringSubmatch(els[id], -1) {
				if o.Tried == emptiedLinksPerFile {
					return
				}
				o.Tried++
				op := &ops.ReplaceText{At: ops.ParagraphAddress(id), Select: html.UnescapeString(m[1]), With: ""}
				tmp := t.TempDir()
				direct, track, settled := filepath.Join(tmp, "d.docx"), filepath.Join(tmp, "t.docx"), filepath.Join(tmp, "s.docx")
				derr := applySpecs(t, f.Path, direct, laws.Direct, op)
				terr := applySpecs(t, f.Path, track, laws.Track, op)
				if derr != nil || terr != nil {
					o.Refused++
					continue
				}
				if err := settleFile(track, settled, true); err != nil {
					t.Fatalf("%s: accepting: %v", id, err)
				}
				for k, out := range []string{direct, settled} {
					if n := len(emptyLink.FindAllString(mainXML(t, out), -1)) - before; n > 0 {
						o.Leftover[k] += n
						if len(o.Notes) < 5 {
							o.Notes = append(o.Notes, f.Name+" "+id+" "+[]string{"direct", "track then accept"}[k]+": "+bodyParagraph(mainXML(t, out), id))
						}
					}
				}
				_, d := paragraphElements(readMarkup(t, direct))
				_, s := paragraphElements(readMarkup(t, settled))
				if d[id] != s[id] {
					o.Differ++
					if len(o.Notes) < 5 {
						o.Notes = append(o.Notes, f.Name+" "+id+" differs: "+firstDifference(s[id], d[id]))
					}
				}
			}
		}
	})
	var sum emptiedLinkOutcome
	for _, r := range results {
		sum.Tried += r.Value.Tried
		sum.Refused += r.Value.Refused
		sum.Differ += r.Value.Differ
		sum.Leftover[0] += r.Value.Leftover[0]
		sum.Leftover[1] += r.Value.Leftover[1]
		for _, n := range r.Value.Notes {
			t.Log(n)
		}
	}
	t.Logf("%d files, %d links emptied: %d refused; empty links left: direct %d, track then accept %d; read differently %d",
		len(results), sum.Tried, sum.Refused, sum.Leftover[0], sum.Leftover[1], sum.Differ)
	if sum.Leftover != [2]int{} || sum.Differ != 0 {
		t.Errorf("empty links left %v, read differently %d; want none", sum.Leftover, sum.Differ)
	}
	if !corpustest.Sharded() && sum.Tried-sum.Refused == 0 {
		t.Error("no link was emptied")
	}
}
