package apply

import (
	"crypto/sha256"
	"encoding/hex"
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// linkWordFiles is how many corpus files (in walk order) the link-word
// sweep reads.
const linkWordFiles = 200

// linkWordOutcome counts what putting a word at the start of every link
// of a paragraph did in one file, per change mode.
type linkWordOutcome struct {
	// Tried: paragraphs with a link. Same: (direct) read shows the
	// paragraph as sent. Links: as many links as sent. Split: more links
	// than sent. Refused: the plan was refused.
	Tried, Same, Links, Split, Refused [2]int
	// Diffs holds the first splits seen.
	Diffs []string
}

// TestReplaceLinkWordCorpus puts the word "new " at the start of every
// link's text of each body paragraph with a link, in the first
// linkWordFiles corpus files, through paragraph.replace in either mode
// (one plan per paragraph), and counts the paragraphs whose markup
// after the write holds as many links as the html sent, and those
// whose links split (a link of the new word beside the old link). No
// paragraph may split. Needs DOCX_CORPUS.
func TestReplaceLinkWordCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "all", dir, func([]byte) bool { return true })
	paths = paths[:min(len(paths), linkWordFiles)]
	modes := [2]string{laws.Direct, laws.Track}
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *linkWordOutcome) {
		b, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := model.OpenDocument(b); err != nil {
			return
		}
		sum := sha256.Sum256(b)
		base := ops.SourceHash("sha256:" + hex.EncodeToString(sum[:]))
		ids, els := paragraphElements(readMarkup(t, f.Path))
		for _, id := range ids {
			if !linkOpen.MatchString(els[id]) {
				continue
			}
			html := linkOpen.ReplaceAllString(els[id], "${0}new ")
			sent := strings.Count(html, "<a ")
			for m, mode := range modes {
				o.Tried[m]++
				p, d := ops.NewPlan(base, "Ann", ops.ChangeMode(mode), &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: html})
				if d != nil {
					o.Refused[m]++
					continue
				}
				r, err := Run(f.Path, p, Options{View: viewOpt})
				if err != nil {
					t.Fatalf("%s %s: %v", mode, id, err)
				}
				if r.Outcome == Rejected {
					o.Refused[m]++
					continue
				}
				_, after := paragraphElements(r.Markup[id])
				got := after[id]
				if mode == laws.Direct && assetSrc.ReplaceAllString(got, "") == assetSrc.ReplaceAllString(html, "") {
					o.Same[m]++
				}
				switch n := strings.Count(got, "<a "); {
				case n == sent:
					o.Links[m]++
				case n > sent:
					o.Split[m]++
					if len(o.Diffs) < 10 {
						o.Diffs = append(o.Diffs, mode+" "+f.Name+" "+id+": sent "+html+"\n  got "+got)
					}
				}
			}
		}
	})
	var total linkWordOutcome
	for _, r := range results {
		for m := range modes {
			total.Tried[m] += r.Value.Tried[m]
			total.Same[m] += r.Value.Same[m]
			total.Links[m] += r.Value.Links[m]
			total.Split[m] += r.Value.Split[m]
			total.Refused[m] += r.Value.Refused[m]
		}
		total.Diffs = append(total.Diffs, r.Value.Diffs...)
	}
	for m, mode := range modes {
		t.Logf("%s: %d files, %d paragraphs with a link: %d read as sent, %d as many links as sent, %d split, %d refused",
			mode, len(results), total.Tried[m], total.Same[m], total.Links[m], total.Split[m], total.Refused[m])
	}
	for _, d := range total.Diffs {
		t.Errorf("split: %s", d)
	}
}
