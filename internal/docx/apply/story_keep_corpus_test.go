package apply

import (
	"bytes"
	"maps"
	"os"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// storyKeepCorpus is what TestStoryKeepCorpus found on one document.
type storyKeepCorpus struct {
	// Stories counts the headers and footers read shows; Paired those
	// whose part holds paragraphs and range markers alone.
	Stories, Paired int
	// Identity counts the stories sent back that wrote nothing, by mode.
	Identity map[string]int
	// Wrote are the stories sent back that wrote, as "mode story: why".
	Wrote []string
	// Refused are the refusals of read's markup, by mode, code, path and
	// message head.
	Refused []string
	// Word counts the one-word changes by mode and outcome: "kept" (only
	// the edited paragraph's content changed), "refused", "no word".
	// Its "beside a table, ..." keys count the one-word changes outside
	// every table of a story holding one (ruling B40): "kept" (the tables
	// byte for byte as they were), "lost" (a table changed), or the
	// refusal's code and message head.
	Word map[string]int
}

// storyWord matches a word of three or more letters in the text of
// read's markup: after a tag's end, before the next tag.
var storyWord = regexp.MustCompile(`>([^<>]*?)\b([A-Za-z]{3,})\b`)

// oneWordChanged returns markup with the first word of its text that
// stands in no element with a data-ref (an equation's or placeholder's
// text, which is not editable) changed, or "" when it has none.
func oneWordChanged(markup string) string {
	for _, m := range storyWord.FindAllStringSubmatchIndex(markup, -1) {
		open := strings.LastIndexByte(markup[:m[0]+1], '<')
		if open < 0 || strings.Contains(markup[open:m[0]], "data-ref") || strings.HasPrefix(markup[open:], "</") {
			continue
		}
		return markup[:m[5]] + "q" + markup[m[5]:]
	}
	return ""
}

// storyChildren returns the bytes of each element child of the root of
// part xml, the paragraphs and markers of a block content control
// (nested ones too) in its place, and whether every one is a paragraph
// or a range marker.
func storyChildren(t *testing.T, xml string) ([]string, bool) {
	t.Helper()
	doc, err := tree.ParseString(xml)
	if err != nil || doc.Root() == nil {
		t.Fatalf("a story part does not parse: %v", err)
	}
	var out []string
	paired := true
	var walk func(c *tree.Node)
	walk = func(c *tree.Node) {
		for _, k := range c.Elements() {
			if content := model.ChildW(k, "sdtContent"); model.IsW(k, "sdt") && content != nil {
				walk(content)
				continue
			}
			out = append(out, string(k.Bytes()))
			if !model.IsW(k, "p") && model.Classify(k) != model.KindMarker {
				paired = false
			}
		}
	}
	walk(doc.Root())
	return out, paired
}

// firstDiff is a short view of where a and b first differ.
func firstDiff(a, b string) string {
	i := 0
	for i < len(a) && i < len(b) && a[i] == b[i] {
		i++
	}
	cut := func(s string) string {
		from, to := max(0, i-60), min(len(s), i+100)
		return strings.Join(strings.Fields(s[from:to]), " ")
	}
	return "…" + cut(a) + "… → …" + cut(b) + "…"
}

// TestStoryKeepCorpus (DOCX_CORPUS; rulings R2, R4, B21) sends every
// header and footer of the documents TestStoryListsCorpus samples back
// with header.set or footer.set, read's own markup, in both modes, and
// then the same markup with one word changed. Read's markup of a story
// of paragraphs must write nothing; the one-word change must change that
// one paragraph's content alone, its properties and every other
// paragraph as they were. Every plan that wrote is logged with the
// first difference it made, and every refusal with why.
func TestStoryKeepCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "story-lists", dir, func(b []byte) bool {
		return (bytes.Contains(b, []byte("word/header")) || bytes.Contains(b, []byte("word/footer"))) && bytes.Contains(b, []byte("word/numbering.xml"))
	})
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *storyKeepCorpus) {
		o.Identity, o.Word = map[string]int{}, map[string]int{}
		sections := corpusStoryMarkups(t, f.Path)
		parts := storyPartNames(t, f.Path)
		for _, n := range slices.Sorted(maps.Keys(sections)) {
			for _, story := range slices.Sorted(maps.Keys(sections[n])) {
				markup := sections[n][story]
				word, kind, _ := strings.Cut(story, " ")
				part := parts[n][story]
				if part == "" {
					t.Fatalf("section %d %s: read names no part", n, story)
				}
				o.Stories++
				olds, paired := storyChildren(t, partOf(t, f.Path, part))
				if paired {
					o.Paired++
				}
				at := "section:" + strconv.Itoa(n) + " " + story
				for _, mode := range []string{laws.Direct, laws.Track} {
					path := laws.Private(t, f.Path)
					r, err := runText(path, opsText(t, path, mode, setStoryOp(word, strconv.Itoa(n), kind, markup)), Options{View: viewOpt})
					if err != nil {
						t.Fatal(err)
					}
					switch {
					case r.Outcome == Rejected:
						msg := r.Diagnostic.Message
						o.Refused = append(o.Refused, mode+" "+r.Diagnostic.Code+" "+r.Diagnostic.Path+" "+msg[:min(len(msg), 90)])
					case len(r.Parts) == 0:
						o.Identity[mode]++
					default:
						why := []string{}
						for _, p := range r.Parts {
							name := strings.TrimPrefix(p, "/")
							why = append(why, p+" "+firstDiff(partOf(t, f.Path, name), string(zipEntries(t, r.Snapshot)[name])))
						}
						o.Wrote = append(o.Wrote, mode+" "+at+" (paired "+strconv.FormatBool(paired)+"): "+strings.Join(why, "; "))
						if paired && kind == "default" {
							t.Errorf("%s %s: read's own markup of a story of paragraphs wrote %v", mode, at, r.Parts)
						}
					}

					if beside := oneWordBesideTable(markup); beside != "" {
						o.Word[mode+" beside a table, "+besideTable(t, f.Path, part, mode, word, n, kind, beside, olds)]++
					}

					edited := oneWordChanged(markup)
					if edited == "" {
						o.Word[mode+" no word"]++
						continue
					}
					path = laws.Private(t, f.Path)
					r, err = runText(path, opsText(t, path, mode, setStoryOp(word, strconv.Itoa(n), kind, edited)), Options{View: viewOpt})
					if err != nil {
						t.Fatal(err)
					}
					if r.Outcome == Rejected {
						o.Word[mode+" refused"]++
						continue
					}
					news, _ := storyChildren(t, string(zipEntries(t, r.Snapshot)[part]))
					changed := 0
					if len(news) == len(olds) {
						for i := range olds {
							if olds[i] != news[i] {
								changed++
								if storyPPr(olds[i]) != storyPPr(news[i]) {
									changed += 100
								}
							}
						}
					}
					switch {
					case len(news) == len(olds) && changed == 1:
						o.Word[mode+" kept"]++
					case !paired:
						o.Word[mode+" rebuilt (not paired)"]++
					default:
						o.Word[mode+" lost"]++
						t.Errorf("%s %s: one word changed rewrote %d of %d story children (100 per changed w:pPr), want the one paragraph's content", mode, at, changed, len(olds))
					}
				}
			}
		}
	})
	files := 0
	sum := storyKeepCorpus{Identity: map[string]int{}, Word: map[string]int{}}
	refused := map[string]int{}
	for _, r := range results {
		v := r.Value
		if v.Stories == 0 {
			continue
		}
		files++
		sum.Stories += v.Stories
		sum.Paired += v.Paired
		for k, n := range v.Identity {
			sum.Identity[k] += n
		}
		for k, n := range v.Word {
			sum.Word[k] += n
		}
		for _, w := range v.Wrote {
			t.Logf("  wrote: %s %s", r.Name, w)
		}
		for _, why := range v.Refused {
			refused[why]++
		}
	}
	t.Logf("%d documents scanned, %d with a header or footer read shows (%d stories, %d of paragraphs alone): read's markup sent back: direct %d no-ops, track %d no-ops, %d refusals",
		len(results), files, sum.Stories, sum.Paired, sum.Identity[laws.Direct], sum.Identity[laws.Track], len(refused))
	for _, k := range slices.Sorted(maps.Keys(refused)) {
		t.Logf("  %4d refused: %s", refused[k], k)
	}
	for _, k := range slices.Sorted(maps.Keys(sum.Word)) {
		t.Logf("  one word changed, %s: %d", k, sum.Word[k])
	}
	if !corpustest.Sharded() && sum.Stories == 0 {
		t.Error("no corpus document showed a header or footer")
	}
}

// storyPPr is the w:pPr of a paragraph's bytes, "" for none.
func storyPPr(p string) string {
	from := strings.Index(p, "<w:pPr")
	if from < 0 {
		return ""
	}
	to := strings.Index(p[from:], "</w:pPr>")
	if to < 0 {
		return p[from : from+strings.IndexByte(p[from:], '>')+1]
	}
	return p[from : from+to]
}

// storyPartNames returns, per section number (from 1), the part of each
// explicit header and footer read shows, keyed as storyMarkups keys
// them ("header default", ...), relative to the package root.
func storyPartNames(t *testing.T, path string) map[int]map[string]string {
	t.Helper()
	r, err := read.Read(mustRead(t, path), "document", "", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	out := map[int]map[string]string{}
	sections, _ := r.Value["sections"].([]any)
	for i, s := range sections {
		out[i+1] = map[string]string{}
		sec, _ := s.(read.Object)
		stories, _ := sec["stories"].([]any)
		for _, item := range stories {
			story, _ := item.(read.Object)
			if explicit, _ := story["explicit"].(bool); !explicit {
				continue
			}
			scope, _ := story["scope"].(string)
			kind, _ := story["kind"].(string)
			part, _ := story["part"].(string)
			out[i+1][map[string]string{"hdr": "header", "ftr": "footer"}[scope]+" "+kind] = part
		}
	}
	return out
}

// oneWordBesideTable returns read's markup of a story holding a table
// with one word changed outside every table (oneWordChanged of the text
// after the last table, else of the text before the first), or "" when
// the markup holds no table or no such word.
func oneWordBesideTable(markup string) string {
	first, last := strings.Index(markup, "<table"), strings.LastIndex(markup, "</table>")
	if first < 0 || last < 0 {
		return ""
	}
	after := last + len("</table>")
	if w := oneWordChanged(markup[after:]); w != "" {
		return markup[:after] + w
	}
	if w := oneWordChanged(markup[:first]); w != "" {
		return w + markup[first:]
	}
	return ""
}

// besideTable sends html, read's markup of the story of part with one
// word changed beside its tables, back with word.set (section n, kind)
// in mode, and says what came of it: "kept" when every table of the
// story (olds, its children before) is byte for byte as it was, "lost"
// when one is not (a test error), else the refusal.
func besideTable(t *testing.T, doc, part, mode, word string, n int, kind, html string, olds []string) string {
	t.Helper()
	path := laws.Private(t, doc)
	r, err := runText(path, opsText(t, path, mode, setStoryOp(word, strconv.Itoa(n), kind, html)), Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome == Rejected {
		msg := r.Diagnostic.Message
		return "refused " + r.Diagnostic.Code + " " + msg[:min(len(msg), 70)]
	}
	news, _ := storyChildren(t, string(zipEntries(t, r.Snapshot)[part]))
	tables := func(children []string) []string {
		var out []string
		for _, c := range children {
			if strings.HasPrefix(c, "<w:tbl") {
				out = append(out, c)
			}
		}
		return out
	}
	if !slices.Equal(tables(olds), tables(news)) {
		t.Errorf("%s section %d %s %s: one word changed beside a table changed a table", mode, n, word, kind)
		return "lost"
	}
	return "kept"
}
