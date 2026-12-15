package build

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/html"
)

// Notes in read's form. read shows each footnote (endnote) as a
// reference, <sup data-note="footnote" data-note-id="N">, where it
// stands, and its content in <aside data-notes="footnote">, one <div
// data-note-body data-note-id="N"> per note holding the note's
// paragraphs (and tables), the first a paragraph opening with its note
// mark (a placeholder, data-kind="note-mark") and then its content.
// create (given read's whole markup) and the paragraph operations (given
// a paragraph with its notes after it, ruling B11) write each reference
// as a new note of its kind with those blocks, through Notes.AddBlocks:
// the note takes the next free id of its kind. ReadNotes is that
// matching of references to notes, shared by both, with the refusals
// both give: a reference naming no note or a second reference to one
// note (at the reference), a second note with an id, a note no reference
// names, a note with no paragraph or whose first block is a table, and
// one whose first paragraph does not open with its mark (at the aside).
// The mark is read's placeholder, with its data-ref or, for a new note,
// without one (ruling B33): a data-ref on it is accepted and not used.

// NoteError refuses read's notes markup as a whole, at At: the path
// after the html field, "<aside>" for a note, "<sup>" for a reference.
// It is a refusal of the content (errors.Is ErrContent).
type NoteError struct {
	At, Msg string
}

// Error returns the message.
func (e *NoteError) Error() string { return e.Msg }

// Is makes a NoteError a refusal of the content.
func (e *NoteError) Is(target error) bool { return target == ErrContent }

// InNoteError is a refusal of the content of one note of read's notes
// markup, Err, which keeps its own path (an element, an attribute); its
// message names the note.
type InNoteError struct {
	Kind NoteKind
	ID   string
	Err  error
}

// Prefix is what the message of a refusal in the note starts with.
func (e *InNoteError) Prefix() string {
	return e.Kind.Name() + " " + e.ID + " in <aside data-notes>: "
}

// Error returns the message: Err's, naming the note.
func (e *InNoteError) Error() string { return e.Prefix() + e.Err.Error() }

// Unwrap returns the refusal of the note's content.
func (e *InNoteError) Unwrap() error { return e.Err }

// noteKey names a note of read's markup: its kind and data-note-id.
type noteKey struct {
	kind NoteKind
	id   string
}

// ReadNotesOptions are what the caller of NewReadNotes checks.
type ReadNotesOptions struct {
	// Para checks the properties of a note's paragraph (in its tables'
	// cells too), the style above all: nil accepts any.
	Para func(a html.ParaAttrs) error
	// Fresh makes a note paragraph's atoms new content (dropping read's
	// addresses, refusing what cannot be new); nil leaves them as they
	// are, for AddBlocks to check.
	Fresh func(atoms []html.Atom) ([]html.Atom, error)
	// NoTables, when set, refuses writing a note that holds a table,
	// with this message (at the aside).
	NoTables string
}

// ReadNotes are the notes of read's <aside data-notes>, by kind and id,
// each written once where its reference stands (Write).
type ReadNotes struct {
	byID     map[noteKey]*readNote
	order    []noteKey
	noTables string
}

// readNote is one note to write: its blocks (the first paragraph's
// content after the note mark), and whether a reference has written it.
type readNote struct {
	blocks []NoteBlock
	used   bool
}

// NewReadNotes checks and lowers the notes of read's <aside
// data-notes>: footnotes and endnotes of one or more paragraphs, the
// first opening with its note mark. A note's dialect error, a second
// note of a kind with an id, a note with no paragraph or opening with a
// table, a note whose first paragraph does not open with its mark
// (NoteError) and content that cannot be built (InNoteError) are
// refused.
func NewReadNotes(notes []html.Note, opt ReadNotesOptions) (*ReadNotes, error) {
	r := &ReadNotes{byID: map[noteKey]*readNote{}, noTables: opt.NoTables}
	for _, n := range notes {
		k := noteKey{KindOf(n.Endnote), n.ID}
		name := k.kind.Name()
		if n.Err != nil {
			return nil, &NoteError{At: "<aside>", Msg: name + " " + n.ID + " in <aside data-notes>: " + n.Err.Error()}
		}
		if r.byID[k] != nil {
			return nil, &NoteError{At: "<aside>", Msg: "two notes in <aside data-notes> have data-note-id " + strconv.Quote(n.ID) + " (" + name + "s)"}
		}
		if err := markInRevision(k, n.Items); err != nil {
			return nil, err
		}
		blocks, err := Blocks(n.Items)
		if err != nil {
			return nil, &InNoteError{Kind: k.kind, ID: k.id, Err: err}
		}
		nb, err := noteBlocks(k, blocks, opt)
		if err != nil {
			return nil, err
		}
		r.byID[k] = &readNote{blocks: nb}
		r.order = append(r.order, k)
	}
	return r, nil
}

// noteBlocks returns the blocks of note k: the first is a paragraph that
// opens with its note mark, which is dropped (the note writer writes
// it); the paragraphs after it, in the note or in its tables' cells,
// hold no mark.
func noteBlocks(k noteKey, blocks []Block, opt ReadNotesOptions) ([]NoteBlock, error) {
	name := k.kind.Name()
	if len(blocks) == 0 {
		return nil, &NoteError{At: "<aside>", Msg: name + " " + k.id + " in <aside data-notes> has no paragraph; a note is written as one or more paragraphs and tables"}
	}
	out := make([]NoteBlock, 0, len(blocks))
	for i, b := range blocks {
		if b.Table != nil {
			if i == 0 {
				return nil, &NoteError{At: "<aside>", Msg: name + " " + k.id + " in <aside data-notes> has a table before its first paragraph; a note opens with a paragraph holding its note mark, so a mark in a table cell is not written"}
			}
			if err := noteTable(k, b.Table, opt); err != nil {
				return nil, err
			}
			out = append(out, NoteBlock{Table: b.Table})
			continue
		}
		p := b.Para
		if err := notePara(k, p.Attrs, opt); err != nil {
			return nil, err
		}
		atoms := p.Atoms
		if i == 0 {
			if len(atoms) == 0 || !isNoteMark(atoms[0]) {
				return nil, &NoteError{At: "<aside>", Msg: name + " " + k.id + " in <aside data-notes>: its first paragraph must open with its note mark (<opaque data-kind=\"note-mark\">), as read shows it"}
			}
			atoms = atoms[1:]
		}
		if err := secondMark(k, atoms); err != nil {
			return nil, err
		}
		body, err := fresh(k, atoms, opt)
		if err != nil {
			return nil, err
		}
		out = append(out, NoteBlock{Attrs: p.Attrs, Body: body})
	}
	return out, nil
}

// notePara checks the properties of a paragraph of note k (opt.Para).
func notePara(k noteKey, a html.ParaAttrs, opt ReadNotesOptions) error {
	if opt.Para == nil {
		return nil
	}
	if err := opt.Para(a); err != nil {
		return &InNoteError{Kind: k.kind, ID: k.id, Err: err}
	}
	return nil
}

// fresh is a paragraph's atoms of note k as new content (opt.Fresh).
func fresh(k noteKey, atoms []html.Atom, opt ReadNotesOptions) ([]html.Atom, error) {
	if opt.Fresh == nil {
		return atoms, nil
	}
	out, err := opt.Fresh(atoms)
	if err != nil {
		return nil, &InNoteError{Kind: k.kind, ID: k.id, Err: err}
	}
	return out, nil
}

// noteTable checks the cells of a table in note k, nested tables
// included, as the note's own paragraphs are checked.
func noteTable(k noteKey, t *Table, opt ReadNotesOptions) error {
	for _, r := range t.Rows {
		for _, c := range r.Cells {
			for _, b := range c.Blocks {
				if b.Table != nil {
					if err := noteTable(k, b.Table, opt); err != nil {
						return err
					}
					continue
				}
				if err := notePara(k, b.Para.Attrs, opt); err != nil {
					return err
				}
				if err := secondMark(k, b.Para.Atoms); err != nil {
					return err
				}
				if _, err := fresh(k, b.Para.Atoms, opt); err != nil {
					return err
				}
			}
		}
	}
	return nil
}

// markInRevision refuses a note mark of note k inside <del> or <ins>,
// naming the mark: a new note's mark carries no revision markup, and the
// note writer, which writes the mark itself, would drop the revision.
func markInRevision(k noteKey, items []html.Item) error {
	for _, it := range items {
		a := it.Atom
		if it.Kind != html.ItemAtom || a.Kind != html.AtomOpaque || a.PlaceholderKind != "note-mark" {
			continue
		}
		wrap := ""
		switch {
		case a.Del.OK:
			wrap = "del"
		case a.Ins.OK:
			wrap = "ins"
		default:
			continue
		}
		return &InNoteError{Kind: k.kind, ID: k.id, Err: contentErr("its note mark (<opaque data-kind=\"note-mark\">) is inside <%s>: a new note's mark carries no revision markup", wrap)}
	}
	return nil
}

// secondMark refuses a new note's mark (<opaque data-kind="note-mark">
// without data-ref, ruling B33) among atoms of note k other than the one
// opening its first paragraph: a note has one mark. A mark with read's
// data-ref there is a placeholder, refused as such by the note writer.
func secondMark(k noteKey, atoms []html.Atom) error {
	for _, a := range atoms {
		if a.Kind == html.AtomOpaque && a.PlaceholderKind == "note-mark" && a.Ref == "" {
			return &InNoteError{Kind: k.kind, ID: k.id, Err: contentErr("a note has one note mark (<opaque data-kind=\"note-mark\">), opening its first paragraph")}
		}
	}
	return nil
}

// isNoteMark reports whether a is read's placeholder for a note's mark,
// outside a link or field (a new note's mark is neither).
func isNoteMark(a html.Atom) bool {
	return a.Kind == html.AtomOpaque && a.PlaceholderKind == "note-mark" && !a.Link.OK && !a.Field.OK
}

// Writer returns the Options.ReadNote that writes, through w, the note
// of the kind a reference names and returns its reference. A reference
// naming no note, and a second reference to one note, are refused at
// the reference (NoteError); a refusal of the note's content is an
// InNoteError.
func (r *ReadNotes) Writer(w *Notes) func(kind NoteKind, id string) (Note, error) {
	return func(kind NoteKind, id string) (Note, error) {
		k := noteKey{kind, id}
		n := r.byID[k]
		if n == nil {
			return Note{}, &NoteError{At: "<sup>", Msg: "<sup data-note-id=" + strconv.Quote(id) + "> names no note in <aside data-notes=\"" + kind.Name() + "\">: put the note's content there, or write the note inline as <" + kind.Name() + ">"}
		}
		if n.used {
			return Note{}, &NoteError{At: "<sup>", Msg: "a second reference to " + kind.Name() + " " + id + ": each note in <aside data-notes> is referenced once"}
		}
		n.used = true
		if r.noTables != "" {
			for _, b := range n.blocks {
				if b.Table != nil {
					return Note{}, &NoteError{At: "<aside>", Msg: kind.Name() + " " + id + " in <aside data-notes> has a table: " + r.noTables}
				}
			}
		}
		note, err := w.AddBlocks(kind, n.blocks)
		if err != nil {
			return Note{}, &InNoteError{Kind: kind, ID: id, Err: err}
		}
		return note, nil
	}
}

// Unreferenced refuses the first note no reference wrote (at the
// aside); nil when every note was written.
func (r *ReadNotes) Unreferenced() error {
	for _, k := range r.order {
		if !r.byID[k].used {
			return &NoteError{At: "<aside>", Msg: k.kind.Name() + " " + k.id + " in <aside data-notes> has no reference: no <sup data-note=" + strconv.Quote(k.kind.Name()) + " data-note-id=" + strconv.Quote(k.id) + "> names it"}
		}
	}
	return nil
}
