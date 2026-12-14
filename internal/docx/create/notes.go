package create

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/html"
)

// read's notes markup. read shows each footnote as a reference, <sup
// data-note="footnote" data-note-id="N">, where it stands, and its
// content in <aside data-notes="footnote">, one <div data-note-body
// data-note-id="N"> per note holding the note's paragraph: its note mark
// (a placeholder, data-kind="note-mark") and then its content. create
// writes each reference as a new footnote with that content, through the
// footnote writer (build.Footnotes.AddParagraph): the note takes the
// next free id, so ids are renumbered in reference order.

// readNotes are the notes of read's <aside data-notes>, by id, written
// where their references stand.
type readNotes struct {
	byID   map[string]*readNote
	order  []string
	writer *build.Footnotes
}

// readNote is one note to write: its paragraph's properties, its content
// after the note mark, and whether a reference has written it.
type readNote struct {
	attrs html.ParaAttrs
	body  []html.Atom
	used  bool
}

// noteStyles are the paragraph styles a note's paragraph may name: the
// template's and the footnote text style the first note adds.
func noteStyle(id string) bool { return templateStyles[id] || id == "FootnoteText" }

// lowerNotes checks and lowers the notes of read's <aside data-notes>:
// footnotes of one paragraph that opens with its note mark. An endnote,
// a second note with an id, a note of several paragraphs or with a table,
// a note whose paragraph does not open with its mark, and content create
// cannot build are refused at a path into the HTML.
func lowerNotes(notes []html.Note) (*readNotes, error) {
	r := &readNotes{byID: map[string]*readNote{}}
	for _, n := range notes {
		if n.Endnote {
			return nil, refuse("html<endnote>", "endnote %s in <aside data-notes=\"endnote\">: endnotes cannot be written; only footnotes", n.ID)
		}
		if n.Err != nil {
			return nil, refuse("html<aside>", "footnote %s in <aside data-notes>: %s", n.ID, n.Err.Error())
		}
		if r.byID[n.ID] != nil {
			return nil, refuse("html<aside>", "two notes in <aside data-notes> have data-note-id %q", n.ID)
		}
		blocks, err := build.Blocks(n.Items)
		if err != nil {
			return nil, inNote(n.ID, contentRefusal(err))
		}
		if len(blocks) != 1 || blocks[0].Para == nil {
			what := "a table"
			if len(blocks) != 1 {
				what = "several paragraphs"
				if len(blocks) == 0 {
					what = "no paragraph"
				}
			}
			return nil, refuse("html<aside>", "footnote %s in <aside data-notes> has %s; a note is written as one paragraph", n.ID, what)
		}
		p := blocks[0].Para
		if c := p.Attrs.Class; c.OK && !noteStyle(c.V) {
			return nil, refuse("html@class", "footnote %s in <aside data-notes>: class %q names no paragraph style of a new document", n.ID, c.V)
		}
		atoms := p.Atoms
		if len(atoms) == 0 || !isNoteMark(atoms[0]) {
			return nil, refuse("html<aside>", "footnote %s in <aside data-notes>: its paragraph must open with its note mark (<opaque data-kind=\"note-mark\">), as read shows it", n.ID)
		}
		body, err := fresh(atoms[1:])
		if err != nil {
			return nil, inNote(n.ID, err)
		}
		r.byID[n.ID] = &readNote{attrs: p.Attrs, body: body}
		r.order = append(r.order, n.ID)
	}
	return r, nil
}

// isNoteMark reports whether a is read's placeholder for a note's mark,
// outside a link or field (a new note's mark is neither).
func isNoteMark(a html.Atom) bool {
	return a.Kind == html.AtomOpaque && a.PlaceholderKind == "note-mark" && !a.Link.OK && !a.Field.OK
}

// write writes the note a reference names and returns its reference. A
// reference naming no note, and a second reference to one note, are
// refused at the reference.
func (r *readNotes) write(id string) (build.Note, error) {
	n := r.byID[id]
	if n == nil {
		return build.Note{}, refuse("html<sup>", "<sup data-note-id=%q> names no note in <aside data-notes=\"footnote\">: put the note's content there, or write it as a <footnote>", id)
	}
	if n.used {
		return build.Note{}, refuse("html<sup>", "a second reference to footnote %s: each note in <aside data-notes> is referenced once", id)
	}
	n.used = true
	note, err := r.writer.AddParagraph(n.attrs, n.body)
	if err != nil {
		return build.Note{}, inNote(id, contentRefusal(err))
	}
	return note, nil
}

// unreferenced refuses the first note no reference wrote.
func (r *readNotes) unreferenced() error {
	for _, id := range r.order {
		if !r.byID[id].used {
			return refuse("html<aside>", "footnote %s in <aside data-notes> has no reference: no <sup data-note=\"footnote\" data-note-id=%q> in the body", id, id)
		}
	}
	return nil
}

// inNote names the note a refusal of its content is about.
func inNote(id string, err error) error {
	if e, ok := errors.AsType[*Error](err); ok {
		return &Error{Code: e.Code, Path: e.Path, Msg: "footnote " + id + " in <aside data-notes>: " + e.Msg}
	}
	return err
}
