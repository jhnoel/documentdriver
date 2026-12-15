package create

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/html"
)

// read's notes markup. read shows each footnote (endnote) as a
// reference, <sup data-note="footnote" data-note-id="N">, where it
// stands, and its content in <aside data-notes="footnote">, one <div
// data-note-body data-note-id="N"> per note holding the note's
// paragraphs and tables, the first a paragraph opening with its note
// mark (a placeholder, data-kind="note-mark") and then its content.
// create writes each reference as a new note of its kind with those
// blocks, through the note writer (build.Notes.AddBlocks), its tables
// built as the body's are: the note takes the next
// free id of its kind, so ids are renumbered in reference order.

// noteKey names a note of read's markup: its kind and data-note-id.
type noteKey struct {
	kind build.NoteKind
	id   string
}

// readNotes are the notes of read's <aside data-notes>, by kind and id,
// written where their references stand.
type readNotes struct {
	byID   map[noteKey]*readNote
	order  []noteKey
	writer *build.Notes
}

// readNote is one note to write: its blocks (the first paragraph's
// content after the note mark), and whether a reference has written it.
type readNote struct {
	paras []build.NoteBlock
	used  bool
}

// noteStyle reports whether a note's paragraph may name style id: the
// template's styles and the note text styles a first note adds.
func noteStyle(id string) bool {
	_, footnoteText, _, _ := build.FootnoteKind.StyleNames()
	_, endnoteText, _, _ := build.EndnoteKind.StyleNames()
	return templateStyles[id] || id == footnoteText || id == endnoteText
}

// lowerNotes checks and lowers the notes of read's <aside data-notes>:
// footnotes and endnotes of one or more paragraphs, the first opening
// with its note mark. A second note of a kind with an id, a note with
// no paragraph or with a table, a note whose first paragraph does not
// open with its mark, and content create cannot build are refused at a
// path into the HTML.
func lowerNotes(notes []html.Note) (*readNotes, error) {
	r := &readNotes{byID: map[noteKey]*readNote{}}
	for _, n := range notes {
		k := noteKey{build.KindOf(n.Endnote), n.ID}
		name := k.kind.Name()
		if n.Err != nil {
			return nil, refuse("html<aside>", "%s %s in <aside data-notes>: %s", name, n.ID, n.Err.Error())
		}
		if r.byID[k] != nil {
			return nil, refuse("html<aside>", "two notes in <aside data-notes> have data-note-id %q (%ss)", n.ID, name)
		}
		blocks, err := build.Blocks(n.Items)
		if err != nil {
			return nil, inNote(k, contentRefusal(err))
		}
		paras, err := noteParagraphs(k, blocks)
		if err != nil {
			return nil, err
		}
		r.byID[k] = &readNote{paras: paras}
		r.order = append(r.order, k)
	}
	return r, nil
}

// noteParagraphs returns the blocks of note k from its blocks: the
// first is a paragraph that opens with its note mark, which is dropped
// (the note writer writes it); the paragraphs after it, in the note or
// in its tables' cells, hold no mark. A note with no paragraph or
// opening with a table, a paragraph style a new document does not have,
// and content create cannot build are refused.
func noteParagraphs(k noteKey, blocks []build.Block) ([]build.NoteBlock, error) {
	name := k.kind.Name()
	if len(blocks) == 0 {
		return nil, refuse("html<aside>", "%s %s in <aside data-notes> has no paragraph; a note is written as one or more paragraphs and tables", name, k.id)
	}
	paras := make([]build.NoteBlock, 0, len(blocks))
	for i, b := range blocks {
		if b.Table != nil {
			if i == 0 {
				return nil, refuse("html<aside>", "%s %s in <aside data-notes> has a table before its first paragraph; a note opens with a paragraph holding its note mark, so a mark in a table cell is not written", name, k.id)
			}
			if err := noteTable(k, b.Table); err != nil {
				return nil, err
			}
			paras = append(paras, build.NoteBlock{Table: b.Table})
			continue
		}
		p := b.Para
		if err := noteClass(k, p.Attrs); err != nil {
			return nil, err
		}
		atoms := p.Atoms
		if i == 0 {
			if len(atoms) == 0 || !isNoteMark(atoms[0]) {
				return nil, refuse("html<aside>", "%s %s in <aside data-notes>: its first paragraph must open with its note mark (<opaque data-kind=\"note-mark\">), as read shows it", name, k.id)
			}
			atoms = atoms[1:]
		}
		body, err := fresh(atoms)
		if err != nil {
			return nil, inNote(k, err)
		}
		paras = append(paras, build.NoteBlock{Attrs: p.Attrs, Body: body})
	}
	return paras, nil
}

// noteClass refuses a paragraph of note k whose class names a paragraph
// style a new document's note does not have.
func noteClass(k noteKey, a html.ParaAttrs) error {
	if c := a.Class; c.OK && !noteStyle(c.V) {
		return refuse("html@"+a.StyleAttr(), "%s %s in <aside data-notes>: %s %q names no paragraph style of a new document", k.kind.Name(), k.id, a.StyleAttr(), c.V)
	}
	return nil
}

// noteTable checks the cells of a table in note k, nested tables
// included, as the note's own paragraphs are checked: each paragraph's
// style and its content as new content (fresh: equations lose their
// addresses, a placeholder, a note mark among them, is refused).
func noteTable(k noteKey, t *build.Table) error {
	for _, r := range t.Rows {
		for _, c := range r.Cells {
			for _, b := range c.Blocks {
				if b.Table != nil {
					if err := noteTable(k, b.Table); err != nil {
						return err
					}
					continue
				}
				if err := noteClass(k, b.Para.Attrs); err != nil {
					return err
				}
				if _, err := fresh(b.Para.Atoms); err != nil {
					return inNote(k, err)
				}
			}
		}
	}
	return nil
}

// isNoteMark reports whether a is read's placeholder for a note's mark,
// outside a link or field (a new note's mark is neither).
func isNoteMark(a html.Atom) bool {
	return a.Kind == html.AtomOpaque && a.PlaceholderKind == "note-mark" && !a.Link.OK && !a.Field.OK
}

// write writes the note of the kind a reference names and returns its
// reference. A reference naming no note, and a second reference to one
// note, are refused at the reference.
func (r *readNotes) write(kind build.NoteKind, id string) (build.Note, error) {
	k := noteKey{kind, id}
	n := r.byID[k]
	if n == nil {
		return build.Note{}, refuse("html<sup>", "<sup data-note-id=%q> names no note in <aside data-notes=\"%s\">: put the note's content there, or write the note inline as <%s>", id, kind.Name(), kind.Name())
	}
	if n.used {
		return build.Note{}, refuse("html<sup>", "a second reference to %s %s: each note in <aside data-notes> is referenced once", kind.Name(), id)
	}
	n.used = true
	note, err := r.writer.AddBlocks(kind, n.paras)
	if err != nil {
		return build.Note{}, inNote(k, contentRefusal(err))
	}
	return note, nil
}

// unreferenced refuses the first note no reference wrote.
func (r *readNotes) unreferenced() error {
	for _, k := range r.order {
		if !r.byID[k].used {
			return refuse("html<aside>", "%s %s in <aside data-notes> has no reference: no <sup data-note=%q data-note-id=%q> in the body", k.kind.Name(), k.id, k.kind.Name(), k.id)
		}
	}
	return nil
}

// inNote names the note a refusal of its content is about.
func inNote(k noteKey, err error) error {
	if e, ok := errors.AsType[*Error](err); ok {
		return &Error{Code: e.Code, Path: e.Path, Msg: k.kind.Name() + " " + k.id + " in <aside data-notes>: " + e.Msg}
	}
	return err
}
