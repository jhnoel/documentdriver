package ops

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// New notes in operations. paragraph.insert, paragraph.replace and
// text.insert write a <footnote> or <endnote> of their html as a
// reference run in the paragraph and a new note in the footnotes or
// endnotes part (build.Notes). The note's content is the author's
// insertion like the reference (direct mode accepts both). A paragraph
// outside the main document's body text (a header, footer, note or
// comment, or a text box) cannot hold one: Word has no notes there.

// noteWriter returns the build.Options.Note of an operation writing into
// paragraph p of part: a note writer over the workspace, or a refusal
// naming why p cannot hold a note.
func (env *Env) noteWriter(part string, p *tree.Node, id string) func(build.NoteKind, []html.Atom) (build.Note, error) {
	if part != env.WS.DocumentPart() {
		return refuseNote("paragraph " + id + " is in a header, footer, note or comment; a footnote or endnote can be written only in the document's body text")
	}
	for a := p.Parent(); a != nil; a = a.Parent() {
		if model.IsW(a, "txbxContent") {
			return refuseNote("paragraph " + id + " is in a text box; Word holds footnotes and endnotes only in the document's body text")
		}
	}
	notes := build.NewNotes(env.WS, build.NoteOptions{
		Track: func(h *core.Handle, group []*tree.Node) error {
			_, err := env.Rev.Insert(h, group)
			return err
		},
		ComplexFields: env.Mode == ModeTrack,
	})
	return notes.Add
}

// refuseNote returns a note writer that refuses every note with msg, at
// the note's element.
func refuseNote(msg string) func(build.NoteKind, []html.Atom) (build.Note, error) {
	return func(kind build.NoteKind, _ []html.Atom) (build.Note, error) {
		return build.Note{}, &build.ElementError{Element: kind.Name(), Msg: msg}
	}
}

// parseRejection is the refusal of an html value that does not parse:
// invalid_operation at field, at field<endnote> for an endnote, or at
// field@attr for an attribute's value (html.AttrError).
func parseRejection(err error, field string) error {
	var el *build.ElementError
	if errors.As(err, &el) && (el.Element == "footnote" || el.Element == "endnote") {
		return reject("invalid_operation", field+"<"+el.Element+">", "%s", err.Error())
	}
	if at, ok := errors.AsType[*html.AttrError](err); ok {
		return reject("invalid_operation", field+"@"+at.Attr, "%s", err.Error())
	}
	return reject("invalid_operation", field, "%s", err.Error())
}
