package apply

import (
	"bytes"
	"maps"
	"os"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// keptNoteRef matches an existing note's reference in read's markup: its
// kind and data-note-id.
var keptNoteRef = regexp.MustCompile(`<sup data-note="(footnote|endnote)" data-note-id="([^"]*)" data-ref=`)

// planNotesOutcome is what one plan did: "no-op" (committed, no part
// written), "wrote" (committed, parts written) or the refusal's code and
// path.
func planNotesOutcome(t *testing.T, src, mode string, spec ops.Spec) string {
	t.Helper()
	path := laws.Private(t, src)
	text := planOf(t, path, mode, spec)
	r, err := runText(path, text, Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome == Previewed {
		if r, err = runText(path, text, Options{Commit: r.PreviewKey, Now: "2026-01-01T00:00:00Z", View: viewOpt}); err != nil {
			t.Fatal(err)
		}
	}
	switch {
	case r.Outcome == Rejected:
		return r.Diagnostic.Code + " " + r.Diagnostic.Path
	case r.Outcome != Committed:
		t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
	case len(r.Parts) > 0:
		return "wrote " + strings.Join(r.Parts, " ")
	}
	return "no-op"
}

// planNotesCorpus counts, on one document, the body paragraphs with a
// reference to a note of several paragraphs, and the outcomes of sending
// each back (paragraph.replace alone and with its notes' asides, in each
// mode; paragraph.insert with them), by outcome.
type planNotesCorpus struct {
	Paragraphs int
	Outcomes   map[string]int
}

// notesAsides returns read's asides (markup m) holding just the notes
// paragraph markup el references, and whether one of them has several
// paragraphs.
func notesAsides(m, el string) (string, bool) {
	divs := map[string]string{}
	several := false
	for _, r := range keptNoteRef.FindAllStringSubmatch(el, -1) {
		div, ok := noteDivOf(m, r[1], r[2])
		if !ok {
			continue
		}
		divs[r[1]] += `<div data-note-body="` + r[1] + `" data-note-id="` + r[2] + `">` + div + `</div>`
		several = several || strings.Count(div, "<p ") > 1
	}
	var s string
	for _, kind := range []string{"footnote", "endnote"} {
		if divs[kind] != "" {
			s += "\n" + `<aside data-notes="` + kind + `">` + divs[kind] + `</aside>`
		}
	}
	return s, several
}

// TestPlanNotesCorpus (DOCX_CORPUS) sends read's own markup of every body
// paragraph that references a note of several paragraphs back through
// the paragraph operations that take notes (ruling B11): by
// paragraph.replace, the paragraph's element alone and with read's
// asides of its notes, in both modes, it writes nothing (or is refused),
// and the asides change nothing (the same outcome); by paragraph.insert
// it is refused, with the asides or without (its references are
// existing content, and the asides then notes no new reference names). The counts are logged by outcome.
func TestPlanNotesCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "notes", dir, func(b []byte) bool {
		return bytes.Contains(b, []byte("footnotes.xml")) || bytes.Contains(b, []byte("endnotes.xml"))
	})
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *planNotesCorpus) {
		o.Outcomes = map[string]int{}
		m := readMarkup(t, f.Path)
		body := m
		if at := strings.Index(m, "\n<aside data-notes="); at >= 0 {
			body = m[:at]
		}
		ids, els := paragraphElements(body)
		for _, id := range ids {
			el := els[id]
			asides, several := notesAsides(m, el)
			if !several {
				continue
			}
			o.Paragraphs++
			for _, mode := range []string{laws.Direct, laws.Track} {
				alone := planNotesOutcome(t, f.Path, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: el})
				with := planNotesOutcome(t, f.Path, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: el + asides})
				o.Outcomes["replace "+mode+" alone: "+alone]++
				o.Outcomes["replace "+mode+" with asides: "+with]++
				if strings.HasPrefix(alone, "wrote") || strings.HasPrefix(with, "wrote") || alone != with {
					t.Errorf("%s %s: read's markup sent back: alone %s, with its notes %s", mode, id, alone, with)
				}
			}
			bare := planNotesOutcome(t, f.Path, laws.Direct, &ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "after", HTML: ops.ParagraphContent{Items: []string{el}}})
			with := planNotesOutcome(t, f.Path, laws.Direct, &ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "after", HTML: ops.ParagraphContent{Items: []string{el + asides}}})
			o.Outcomes["insert alone: "+bare]++
			o.Outcomes["insert with asides: "+with]++
			if refused := func(s string) bool { return s != "no-op" && !strings.HasPrefix(s, "wrote") }; !refused(bare) || !refused(with) {
				t.Errorf("%s: paragraph.insert of read's markup: alone %s, with its notes %s; want refusals", id, bare, with)
			}
		}
	})
	files, paras := 0, 0
	total := map[string]int{}
	for _, r := range results {
		if r.Value.Paragraphs == 0 {
			continue
		}
		files++
		paras += r.Value.Paragraphs
		for k, n := range r.Value.Outcomes {
			total[k] += n
		}
	}
	t.Logf("%d documents, %d body paragraphs referencing a note of several paragraphs", files, paras)
	for _, k := range slices.Sorted(maps.Keys(total)) {
		t.Logf("%6d  %s", total[k], k)
	}
}
