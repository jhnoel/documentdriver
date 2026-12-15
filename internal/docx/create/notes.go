package create

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/html"
)

// read's notes markup. create writes each reference of read's <aside
// data-notes> as a new note of its kind with that note's blocks
// (build.ReadNotes, shared with the paragraph operations), its tables
// built as the body's are: the note takes the next free id of its kind,
// so ids are renumbered in reference order.

// noteStyle reports whether a note's paragraph may name style id: the
// template's styles and the note text styles a first note adds.
func noteStyle(id string) bool {
	_, footnoteText, _, _ := build.FootnoteKind.StyleNames()
	_, endnoteText, _, _ := build.EndnoteKind.StyleNames()
	return templateStyles[id] || id == footnoteText || id == endnoteText
}

// lowerNotes checks and lowers the notes of read's <aside data-notes>
// (build.NewReadNotes): a paragraph style a new document's note does not
// have, and content create cannot build (a placeholder: fresh), are
// refused at a path into the HTML.
func lowerNotes(notes []html.Note) (*build.ReadNotes, error) {
	r, err := build.NewReadNotes(notes, build.ReadNotesOptions{Para: noteClass, Fresh: fresh})
	return r, noteRefusal(err)
}

// noteClass refuses a note paragraph whose class names a paragraph style
// a new document's note does not have.
func noteClass(a html.ParaAttrs) error {
	if c := a.Class; c.OK && !noteStyle(c.V) {
		return refuse("html@"+a.StyleAttr(), "%s %q names no paragraph style of a new document", a.StyleAttr(), c.V)
	}
	return nil
}

// noteRefusal maps a refusal of read's notes markup (build.NoteError,
// build.InNoteError) to create's, at a path into the HTML.
func noteRefusal(err error) error {
	if err == nil {
		return nil
	}
	if e, ok := errors.AsType[*build.NoteError](err); ok {
		return refuse("html"+e.At, "%s", e.Msg)
	}
	if in, ok := errors.AsType[*build.InNoteError](err); ok {
		inner := contentRefusal(in.Err)
		if e, ok := errors.AsType[*Error](inner); ok {
			return &Error{Code: e.Code, Path: e.Path, Msg: in.Prefix() + e.Msg}
		}
		return inner
	}
	return err
}
