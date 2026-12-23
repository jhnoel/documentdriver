package ops

import (
	"errors"
	"reflect"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
)

// Notes in read's form (ruling B11). paragraph.insert and
// paragraph.replace take a note as read shows it, as create does: the
// reference, <sup data-note="footnote" data-note-id="N"> without
// data-ref, in the paragraph, and the note's paragraphs in a trailing
// <aside data-notes="footnote"> of the same html value
// (html.SplitNotes). Each reference becomes a new note with those
// paragraphs (build.ReadNotes, create's matching and refusals, through
// the operation's note writer, so tracked it is recorded as a
// <footnote>'s is). A <sup data-note> with read's data-ref is an existing
// note's reference, a placeholder kept as it is; paragraph.replace
// accepts that note's content in the aside too, as read shows it, and
// refuses it changed (a note's paragraphs are edited by their ids).
// <footnote> and <endnote> are the one-paragraph short form of the same.

// errNoteTables refuses a table in a note a plan writes: track mode
// cannot record one, and direct mode leaves what track mode then
// accept leaves (R9).
const errNoteTables = "a note a plan writes holds paragraphs only (create writes notes with tables)"

// parseNotesForm is parseParagraph for an html value that may carry
// notes in read's form: its content, with references to new notes
// (html.ParseFragmentNoteRefs), and its trailing asides' notes.
func parseNotesForm(s string, inline func([]html.Item) ([]html.Atom, error)) (paragraphHTML, error) {
	content, asides, err := html.SplitNotes(s)
	if err != nil {
		return paragraphHTML{}, err
	}
	c, err := parseParagraph(content, inline, html.ParseFragmentNoteRefs)
	if err != nil || asides == "" {
		return c, err
	}
	if c.Notes, err = html.ParseNotes(asides, math.LaTeXToOMML); err != nil {
		return paragraphHTML{}, err
	}
	return c, nil
}

// keptNote is the note of a reference the html keeps (a placeholder).
type keptNote struct {
	kind build.NoteKind
	id   string
	// ref is the reference's address, data-ref.
	ref string
}

// keptNoteOf returns the note of placeholder ph, sent back as ref, when
// it is a note reference.
func keptNoteOf(ph model.Placeholder, ref string) (keptNote, bool) {
	if ph.Key == nil || ph.Kind != "footnote" && ph.Kind != "endnote" {
		return keptNote{}, false
	}
	return keptNote{kind: build.KindOf(ph.Kind == "endnote"), id: model.AttrOr(ph.Key, "id"), ref: ref}, true
}

// keptNoteReference refuses, at field, a note reference with read's
// data-ref among the atoms of a new paragraph (ruling B35): it names a
// note of the document, which a new paragraph would either reference a
// second time or copy, and the agent asked for neither. A new note is
// asked for in plan terms: the reference without data-ref and the
// note's paragraphs in the value's aside.
func keptNoteReference(atoms []html.Atom, field string) error {
	for _, a := range atoms {
		if a.Kind == html.AtomOpaque && a.Ref != "" && (a.PlaceholderKind == "footnote" || a.PlaceholderKind == "endnote") {
			return reject("invalid_operation", field, "data-ref %s: a note reference with data-ref names a note of the document; for a new note leave out data-ref and give the note in an aside", a.Ref)
		}
	}
	return nil
}

// planNotes checks the notes of html value c (field) before anything is
// written: create's refusals of the notes themselves (build.NewReadNotes),
// a paragraph style the document does not declare, and, for each note of
// a reference the html keeps (kept), content other than what read shows
// for that note. It returns the notes the html's references write (nil
// for none).
func (env *Env) planNotes(c paragraphHTML, field string, kept []keptNote) (*build.ReadNotes, error) {
	if len(c.Notes) == 0 {
		return nil, nil
	}
	styles, fault := env.readStyles()
	para := func(a html.ParaAttrs) error {
		id := build.StyleOf(a)
		switch {
		case id == "":
			return nil
		case fault != "":
			return styleUnreadable(field+"@"+a.StyleAttr(), id, fault)
		case !paragraphStyleDeclared(styles, id):
			return reject("not_found", field+"@"+a.StyleAttr(), "%s %q is not a declared paragraph style of the document", a.StyleAttr(), id)
		}
		return nil
	}
	// A kept note's content is only compared with read's, never built:
	// what a plan cannot write (revision marks, a table) may be in it.
	keep := map[keptNote]string{}
	for _, k := range kept {
		keep[keptNote{kind: k.kind, id: k.id}] = k.ref
	}
	var fresh []html.Note
	var shown map[keptNote]html.Note
	seen := map[keptNote]bool{}
	for _, n := range c.Notes {
		k := keptNote{kind: build.KindOf(n.Endnote), id: n.ID}
		ref, ok := keep[k]
		if !ok {
			fresh = append(fresh, n)
			continue
		}
		if seen[k] {
			return nil, reject("invalid_operation", field+"<aside>", "two notes in <aside data-notes> have data-note-id %q (%ss)", n.ID, k.kind.Name())
		}
		seen[k] = true
		if shown == nil {
			var err error
			if shown, err = env.shownNotes(); err != nil {
				return nil, reject("invalid_operation", field+"<aside>", "the document's notes cannot be compared with the html's: %s", err.Error())
			}
		}
		if !sameNote(shown[k], n) {
			return nil, reject("invalid_operation", field+"<aside>", "%s %s in <aside data-notes> is the note of %s, a reference the html keeps, and its content differs from what read shows: edit a note's paragraphs with the text operations and paragraph.format at their ids, or leave the note out", k.kind.Name(), k.id, ref)
		}
	}
	read, err := build.NewReadNotes(fresh, build.ReadNotesOptions{Para: para, NoTables: errNoteTables})
	if err != nil {
		return nil, noteRejection(err, field)
	}
	return read, nil
}

// sameNote reports whether note b, as the html sends it, is note a as
// read shows it: the same content, or the same fault of its markup.
func sameNote(a, b html.Note) bool {
	if (a.Err == nil) != (b.Err == nil) || a.Err != nil && a.Err.Error() != b.Err.Error() {
		return false
	}
	return a.Endnote == b.Endnote && a.ID == b.ID && reflect.DeepEqual(a.Items, b.Items)
}

// shownNotes returns the content of each note of the document as read
// shows it now (the working package, earlier operations included), as
// ParseNotes lowers read's asides: what a kept note's content is
// compared with.
func (env *Env) shownNotes() (map[keptNote]html.Note, error) {
	d, err := model.NewDocument(env.ReadModel(), [32]byte{})
	if err != nil {
		return nil, err
	}
	r, err := view.RenderAgent(d, view.Markup, view.Options{Equation: math.OMMLToLaTeX, StoriesOnce: true})
	if err != nil {
		return nil, err
	}
	out := map[keptNote]html.Note{}
	at := strings.Index(r.HTML, "\n<aside data-notes=")
	if at < 0 {
		return out, nil
	}
	notes, err := html.ParseNotes(r.HTML[at:], math.LaTeXToOMML)
	if err != nil {
		return nil, err
	}
	for _, n := range notes {
		out[keptNote{kind: build.KindOf(n.Endnote), id: n.ID}] = n
	}
	return out, nil
}

// noteRejection maps a refusal of an html value's notes, or of the
// content written with them, to the operation's refusal at field: a
// refusal of the notes as a whole at field<aside> or field<sup>, one of
// a note's content at its own path with the note named, a reference that
// cannot stand in the paragraph at field<sup>, anything else as
// buildRejection maps it.
func noteRejection(err error, field string) error {
	if e, ok := errors.AsType[*build.NoteError](err); ok {
		return reject("invalid_operation", field+e.At, "%s", e.Msg)
	}
	if in, ok := errors.AsType[*build.InNoteError](err); ok {
		inner := noteContentRejection(in.Err, field)
		if r, ok := errors.AsType[*Rejection](inner); ok {
			out := *r
			out.Msg = in.Prefix() + r.Msg
			return &out
		}
		return inner
	}
	if el, ok := errors.AsType[*build.ElementError](err); ok && el.Element == "sup" {
		return reject("invalid_operation", field+"<sup>", "%s", el.Msg)
	}
	return buildRejection(err, field)
}

// noteContentRejection maps a refusal of a note's content to the
// operation's: an element at field<element>, an attribute's value at
// field@attribute, an operation's own refusal as it is, and the rest as
// buildRejection maps it.
func noteContentRejection(err error, field string) error {
	if _, ok := errors.AsType[*Rejection](err); ok {
		return err
	}
	if el, ok := errors.AsType[*build.ElementError](err); ok {
		return reject("invalid_operation", field+"<"+el.Element+">", "%s", el.Error())
	}
	if at, ok := errors.AsType[*build.AttributeError](err); ok {
		return reject("invalid_operation", field+"@"+at.Attr, "%s", at.Error())
	}
	return buildRejection(err, field)
}
