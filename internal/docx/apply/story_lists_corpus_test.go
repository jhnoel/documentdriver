package apply

import (
	"bytes"
	"maps"
	"os"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// storyListsCorpus is what TestStoryListsCorpus found on one document.
type storyListsCorpus struct {
	// Stories counts the headers and footers read shows with a list.
	Stories int
	// Identity counts those sent back that wrote nothing, by mode;
	// Wrote those that wrote, as "mode story: parts".
	Identity map[string]int
	Wrote    []string
	// Refused are the refusals, by mode, code, path and message head.
	Refused []string
}

// corpusStoryMarkups is storyMarkups for a corpus document: nil when
// read refuses it.
func corpusStoryMarkups(t *testing.T, path string) map[int]map[string]string {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the corpus the caller named
	if err != nil {
		t.Fatal(err)
	}
	if _, err := read.Read(b, "document", "", read.Options{Equation: math.OMMLToLaTeX}); err != nil {
		return nil
	}
	return storyMarkups(t, path)
}

// TestStoryListsCorpus (DOCX_CORPUS, ruling B21) sends every header and
// footer that read shows with a list back with header.set or
// footer.set, read's own markup, in both modes. None may write the
// numbering part, and track mode writes only where direct mode does;
// the counts of plans that wrote and of refusals, with why, are logged.
func TestStoryListsCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "story-lists", dir, func(b []byte) bool {
		return (bytes.Contains(b, []byte("word/header")) || bytes.Contains(b, []byte("word/footer"))) && bytes.Contains(b, []byte("word/numbering.xml"))
	})
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *storyListsCorpus) {
		o.Identity = map[string]int{}
		sections := corpusStoryMarkups(t, f.Path)
		for _, n := range slices.Sorted(maps.Keys(sections)) {
			for _, story := range slices.Sorted(maps.Keys(sections[n])) {
				markup := sections[n][story]
				if !strings.Contains(markup, ` data-list="`) {
					continue
				}
				o.Stories++
				word, kind, _ := strings.Cut(story, " ")
				wrote := map[string]bool{}
				for _, mode := range []string{laws.Direct, laws.Track} {
					path := laws.Private(t, f.Path)
					r, err := runText(path, opsText(t, path, mode, setStoryOp(word, strconv.Itoa(n), kind, markup)), Options{View: viewOpt})
					if err != nil {
						t.Fatal(err)
					}
					at := "section:" + strconv.Itoa(n) + " " + story
					switch {
					case r.Outcome == Rejected:
						msg := r.Diagnostic.Message
						o.Refused = append(o.Refused, mode+" "+r.Diagnostic.Code+" "+r.Diagnostic.Path+" "+msg[:min(len(msg), 90)])
					case len(r.Parts) == 0:
						o.Identity[mode]++
					default:
						wrote[mode] = true
						o.Wrote = append(o.Wrote, mode+" "+at+": "+strings.Join(r.Parts, " "))
						if slices.Contains(r.Parts, "/word/numbering.xml") {
							t.Errorf("%s %s: read's own markup wrote the numbering part: %v", mode, at, r.Parts)
						}
					}
				}
				if wrote[laws.Track] && !wrote[laws.Direct] {
					t.Errorf("section:%d %s: read's own markup wrote in track mode and not directly", n, story)
				}
			}
		}
	})
	files, stories := 0, 0
	identity := map[string]int{}
	refused := map[string]int{}
	for _, r := range results {
		v := r.Value
		if v.Stories == 0 {
			continue
		}
		files++
		stories += v.Stories
		for mode, n := range v.Identity {
			identity[mode] += n
		}
		for _, w := range v.Wrote {
			t.Logf("  wrote: %s %s", r.Name, w)
		}
		for _, why := range v.Refused {
			refused[why]++
		}
	}
	t.Logf("%d documents scanned, %d with a header or footer read shows with a list (%d stories): read's markup sent back: direct %d no-ops, track %d no-ops, %d refusals",
		len(results), files, stories, identity[laws.Direct], identity[laws.Track], len(refused))
	for _, k := range slices.Sorted(maps.Keys(refused)) {
		t.Logf("  %4d refused: %s", refused[k], k)
	}
	if !corpustest.Sharded() && stories == 0 {
		t.Error("no corpus header or footer showed a list")
	}
}
