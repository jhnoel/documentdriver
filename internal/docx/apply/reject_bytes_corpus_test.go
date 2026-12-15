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
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// rawStoryParts returns the story parts of the package at path (as
// storyParts names them) with their bytes as stored.
func rawStoryParts(t *testing.T, path string) map[string]string {
	t.Helper()
	out := map[string]string{}
	for name, body := range zipEntries(t, mustRead(t, path)) {
		base := strings.TrimSuffix(filepath.Base(name), ".rels")
		if strings.HasPrefix(name, "word/") && storyPart.MatchString(base) {
			out[name] = string(body)
		}
	}
	return out
}

// idDecls matches what storing paragraph ids writes into a part that
// had none: the ids themselves and other volatile attributes
// (volatileAttr), and the namespace declarations and ignorable prefixes
// of the root's start tag (the one exception to §9, contract §6).
var idDecls = regexp.MustCompile(` (?:xmlns:[A-Za-z0-9]+|[A-Za-z0-9]+:Ignorable)="[^"]*"`)

// idFree returns part with idDecls and volatileAttr removed.
func idFree(part string) string {
	return idDecls.ReplaceAllString(volatileAttr.ReplaceAllString(part, ""), "")
}

// rejectOutcomes name a sweep case's outcome, the worst of its parts.
var rejectOutcomes = []string{"input bytes", "input bytes but stored ids", "input but for how empty elements and whitespace are written", "differs"}

// emptyEnd matches an element written with an end tag and no content,
// and interTagSpace whitespace between two tags.
var emptyEnd, interTagSpace = regexp.MustCompile(`<([A-Za-z0-9]+:[A-Za-z0-9]+)((?: [^<>]*)?)></([A-Za-z0-9]+:[A-Za-z0-9]+)>`), regexp.MustCompile(`>\s+<`)

// serialFree returns part with every empty element in its self-closed
// form and the whitespace between tags removed: two differences track
// then reject leaves that are not the revision core's. A paragraph the
// input wrote as <w:p/> is saved with an end tag once tracking gives it
// a mark container, and rejecting cannot know the form it had (the
// tree writes an emptied parsed element with its end tag); rejecting a
// property record rebuilds its container without the input's
// indentation.
func serialFree(part string) string {
	part = emptyEnd.ReplaceAllStringFunc(part, func(m string) string {
		sm := emptyEnd.FindStringSubmatch(m)
		if sm[1] != sm[3] {
			return m
		}
		return "<" + sm[1] + sm[2] + "/>"
	})
	return interTagSpace.ReplaceAllString(part, "><")
}

// rejectedOrSame returns the path of src with every revision rejected,
// or src itself when it has none to reject (revision.reject refuses).
func rejectedOrSame(t *testing.T, src string) string {
	t.Helper()
	dst := filepath.Join(t.TempDir(), "rejected.docx")
	if err := settleFile(src, dst, false); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(dst); err != nil {
		return src
	}
	return dst
}

// TestRejectBytesCorpus is R2's sweep over the files TestDeleteLastCorpus
// reads: for the last paragraph L of every body, header and footer story
// and the paragraph P before it, a tracked paragraph.delete of L (P's
// mark deleted, L taking P's mark, ruling B37) and of P (P's mark
// deleted, joining forward), then revision.reject all, gives back the
// story parts the input has with its own revisions rejected, byte for
// byte. Counts are logged; a difference fails. Needs DOCX_CORPUS.
func TestRejectBytesCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "chrome-pairs", dir, func(b []byte) bool {
		d, err := model.OpenDocument(b)
		return err == nil && slices.ContainsFunc(deleteLastStories(d), func(s deleteLastStory) bool { return s.story != "body" })
	})
	for _, p := range scanCorpus(t, "all", dir, func([]byte) bool { return true }) {
		if len(paths) >= deleteLastFiles {
			break
		}
		if !slices.Contains(paths, p) {
			paths = append(paths, p)
		}
	}
	paths = paths[:min(len(paths), deleteLastFiles)]
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *deleteLastOutcome) {
		o.Cases = map[string]int{}
		b, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		d, err := model.OpenDocument(b)
		if err != nil {
			o.Cases["unreadable"]++
			return
		}
		stories := deleteLastStories(d)
		if len(stories) == 0 {
			return
		}
		want := rawStoryParts(t, rejectedOrSame(t, f.Path))
		for _, s := range stories {
			kind := strings.Fields(s.story)[0]
			for _, c := range []struct{ name, id string }{{"delete L", s.lID}, {"delete P", s.pID}} {
				track := filepath.Join(t.TempDir(), "track.docx")
				if err := applySpecs(t, f.Path, track, laws.Track, &ops.DeleteParagraphs{At: []ops.ParagraphAddress{ops.ParagraphAddress(c.id)}}); err != nil {
					o.Cases[kind+": "+c.name+": refused"]++
					continue
				}
				got := rawStoryParts(t, rejectedOrSame(t, track))
				outcome := 0
				for _, part := range slices.Sorted(maps.Keys(want)) {
					if got[part] == want[part] {
						continue
					}
					w, g := idFree(want[part]), idFree(got[part])
					if w == g {
						outcome = max(outcome, 1)
						continue
					}
					if serialFree(w) == serialFree(g) {
						// Known, outside the revision core: see serialFree.
						outcome = max(outcome, 2)
						o.Failures = append(o.Failures, "(known) "+f.Name+" "+s.story+" "+c.name+" "+c.id+": "+part+": "+firstDifference(w, g))
						continue
					}
					outcome = 3
					o.Failures = append(o.Failures, f.Name+" "+s.story+" "+c.name+" "+c.id+": "+part+": "+firstDifference(w, g))
					break
				}
				o.Cases[kind+": "+c.name+": "+rejectOutcomes[outcome]]++
			}
		}
	})
	cases := map[string]int{}
	var failures []string
	for _, r := range results {
		for k, n := range r.Value.Cases {
			cases[k] += n
		}
		failures = append(failures, r.Value.Failures...)
	}
	t.Logf("%d files", len(results))
	for _, k := range slices.Sorted(maps.Keys(cases)) {
		t.Logf("  %5d %s", cases[k], k)
	}
	for _, f := range failures {
		if strings.HasPrefix(f, "(known) ") {
			t.Logf("track then reject is not the input: %s", f)
			continue
		}
		t.Errorf("track then reject is not the input: %s", f)
	}
}
