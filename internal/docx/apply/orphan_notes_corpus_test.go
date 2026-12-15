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
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// noteState is what a document's notes are: per kind ("footnote",
// "endnote"), the ids of its notes that are not separators, and the
// note ids its references name (in any part).
type noteState struct {
	notes, refs map[string]map[string]bool
}

// orphans returns the "kind:id" of the notes of s that no reference
// names, sorted.
func (s noteState) orphans() []string {
	var out []string
	for kind, ids := range s.notes {
		for id := range ids {
			if !s.refs[kind][id] {
				out = append(out, kind+":"+id)
			}
		}
	}
	slices.Sort(out)
	return out
}

// notesOf reads the notes and note references of every part of the
// document at path.
func notesOf(t *testing.T, path string) noteState {
	t.Helper()
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	s := noteState{notes: map[string]map[string]bool{}, refs: map[string]map[string]bool{}}
	add := func(m map[string]map[string]bool, kind, id string) {
		if m[kind] == nil {
			m[kind] = map[string]bool{}
		}
		m[kind][id] = true
	}
	for _, name := range slices.Sorted(maps.Keys(parts)) {
		if !strings.HasSuffix(name, ".xml") || !bytes.Contains(parts[name], []byte("note")) {
			continue
		}
		doc, err := tree.Parse(parts[name])
		if err != nil {
			continue
		}
		doc.Node().Walk(func(n *tree.Node) bool {
			for _, kind := range []string{"footnote", "endnote"} {
				switch {
				case model.IsW(n, kind+"Reference"):
					add(s.refs, kind, model.AttrOr(n, "id"))
				case model.IsW(n, kind) && n.Parent() != nil && model.IsW(n.Parent(), kind+"s"):
					if typ, ok := model.Attr(n, "type"); !ok || typ == "normal" {
						add(s.notes, kind, model.AttrOr(n, "id"))
					}
				}
			}
			return true
		})
	}
	return s
}

// readNoteBodies matches a note read shows, with its kind and id.
var readNoteBodies = regexp.MustCompile(`<div data-note-body="(footnote|endnote)" data-note-id="([^"]*)">`)

// readNotes returns the "kind:id" of the notes read shows for the
// document at path, sorted.
func readNotes(t *testing.T, path string) []string {
	t.Helper()
	var out []string
	for _, m := range readNoteBodies.FindAllStringSubmatch(readMarkup(t, path), -1) {
		out = append(out, m[1]+":"+m[2])
	}
	slices.Sort(out)
	return slices.Compact(out)
}

// refParagraphs returns the ids of the main document's paragraphs that
// hold a footnote or endnote reference, in order.
func refParagraphs(t *testing.T, path string) []string {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the corpus the caller named
	if err != nil {
		t.Fatal(err)
	}
	d, err := model.OpenDocument(b)
	if err != nil {
		return nil
	}
	ids := d.ParaIDs().IDs
	var order []string
	for _, p := range d.XML.AllParagraphs() {
		id, ok := ids[p]
		if !ok {
			continue
		}
		found := false
		p.Walk(func(n *tree.Node) bool {
			found = found || model.IsW(n, "footnoteReference") || model.IsW(n, "endnoteReference")
			return !found
		})
		if found {
			order = append(order, id.ID)
		}
	}
	return order
}

// orphanCorpus is what TestNoteReferenceRemovedCorpus found on one
// document.
type orphanCorpus struct {
	Paragraphs, Deleted, Tracked, NotesGone int
	Refused                                 map[string]int
}

// maxRefParagraphs bounds the paragraphs deleted per document.
const maxRefParagraphs = 12

// TestNoteReferenceRemovedCorpus (DOCX_CORPUS): on every corpus document
// with notes, paragraph.delete of each paragraph holding a note
// reference (up to maxRefParagraphs), one plan each, in both modes: no
// orphan is introduced (the orphans after are exactly the input's, so a
// note whose last reference went is gone and every other note stays),
// read shows the input's notes that a reference still names, and
// tracked, no note goes (a tracked deletion keeps its reference).
func TestNoteReferenceRemovedCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "notes", dir, func(b []byte) bool {
		return bytes.Contains(b, []byte("footnotes.xml")) || bytes.Contains(b, []byte("endnotes.xml"))
	})
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *orphanCorpus) {
		order := refParagraphs(t, f.Path)
		if len(order) == 0 {
			return
		}
		o.Refused = map[string]int{}
		in := notesOf(t, f.Path)
		inOrphans, inRead := in.orphans(), readNotes(t, f.Path)
		for _, id := range order[:min(len(order), maxRefParagraphs)] {
			o.Paragraphs++
			for _, mode := range []string{"direct", "track"} {
				path := laws.Private(t, f.Path)
				spec := &ops.DeleteParagraphs{At: []ops.ParagraphAddress{ops.ParagraphAddress(id)}}
				if why := commitOrRefusal(t, path, planOf(t, path, mode, spec)); why != "" {
					o.Refused[mode+" "+why]++
					continue
				}
				out := notesOf(t, path)
				if got := out.orphans(); !slices.Equal(got, inOrphans) {
					t.Errorf("%s delete %s: orphans %v, the input's %v", mode, id, got, inOrphans)
				}
				// read shows the input's notes that a reference still names.
				var want []string
				for _, k := range inRead {
					kind, nid, _ := strings.Cut(k, ":")
					if out.refs[kind][nid] {
						want = append(want, k)
					}
				}
				if got := readNotes(t, path); !slices.Equal(got, want) {
					t.Errorf("%s delete %s: read shows notes %v, want %v", mode, id, got, want)
				}
				removed := 0
				for kind, ids := range in.notes {
					for nid := range ids {
						if !out.notes[kind][nid] {
							removed++
						}
					}
				}
				if mode == "track" {
					o.Tracked++
					if removed != 0 {
						t.Errorf("track delete %s: %d notes went", id, removed)
					}
					continue
				}
				o.Deleted++
				o.NotesGone += removed
			}
		}
	})
	files, paras, deleted, tracked, gone := 0, 0, 0, 0, 0
	refused := map[string]int{}
	for _, r := range results {
		v := r.Value
		if v.Paragraphs == 0 {
			continue
		}
		files++
		paras += v.Paragraphs
		deleted += v.Deleted
		tracked += v.Tracked
		gone += v.NotesGone
		for k, n := range v.Refused {
			refused[k] += n
		}
	}
	t.Logf("%d documents scanned, %d with note references: %d paragraphs deleted, direct %d (%d notes removed with their references), tracked %d",
		len(results), files, paras, deleted, gone, tracked)
	for _, k := range slices.Sorted(maps.Keys(refused)) {
		t.Logf("  %4d refused: %s", refused[k], k)
	}
}
