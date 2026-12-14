package ops

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// New footnotes in operations. paragraph.insert, paragraph.replace and
// text.insert write a <footnote> of their html as a reference run in the
// paragraph and a new note in the footnotes part (build.Footnotes). The
// note's content is the author's insertion like the reference (direct
// mode accepts both). A paragraph outside the main document's body text
// (a header, footer, note or comment, or a text box) cannot hold one:
// Word has no footnotes there.

// footnoteWriter returns the build.Options.Footnote of an operation
// writing into paragraph p of part: a note writer over the workspace, or
// a refusal naming why p cannot hold a footnote.
func (env *Env) footnoteWriter(part string, p *tree.Node, id string) func([]html.Atom) (build.Note, error) {
	if part != env.WS.DocumentPart() {
		return refuseFootnote("paragraph " + id + " is in a header, footer, note or comment; a footnote can be written only in the document's body text")
	}
	for a := p.Parent(); a != nil; a = a.Parent() {
		if model.IsW(a, "txbxContent") {
			return refuseFootnote("paragraph " + id + " is in a text box; Word holds footnotes only in the document's body text")
		}
	}
	notes := build.NewFootnotes(env.WS, build.FootnoteOptions{
		Track: func(h *core.Handle, group []*tree.Node) error {
			_, err := env.Rev.Insert(h, group)
			return err
		},
		ComplexFields: env.Mode == ModeTrack,
	})
	return notes.Add
}

// refuseFootnote returns a footnote writer that refuses every note with msg.
func refuseFootnote(msg string) func([]html.Atom) (build.Note, error) {
	return func([]html.Atom) (build.Note, error) {
		return build.Note{}, &build.ElementError{Element: "footnote", Msg: msg}
	}
}

// parseRejection is the refusal of an html value that does not parse:
// invalid_operation at field, or at field<endnote> for an endnote.
func parseRejection(err error, field string) error {
	var el *build.ElementError
	if errors.As(err, &el) && (el.Element == "footnote" || el.Element == "endnote") {
		return reject("invalid_operation", field+"<"+el.Element+">", "%s", err.Error())
	}
	return reject("invalid_operation", field, "%s", err.Error())
}
