package html

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/htmlx"
)

// Notes in document HTML (create): read shows a footnote or endnote as a
// reference, <sup data-note="footnote" data-note-id="N" data-ref>, where
// it stands, and the note's content in <aside data-notes="footnote">, one
// <div data-note-body="footnote" data-note-id="N"> per note. Lowered, a
// reference is a note-ref event (an AtomNote with NoteID) and the aside a
// notes event around one note event per note, which ParseDocumentNotes
// takes out of the document.

// noteRef lowers read's reference to a note: its kind and the id of its
// note in the document's <aside data-notes>. The label it holds is
// derived (the note's number), so it is not read.
func noteRef(n *htmlx.Node, inline bool) ([]ev, error) {
	kind, _ := n.Attr("data-note") // checked below
	if kind != "footnote" && kind != "endnote" {
		return nil, errorf(`<sup data-note> is "footnote" or "endnote", not %q`, kind)
	}
	id, ok := n.Attr("data-note-id")
	if !ok || id == "" {
		return nil, errorf(`<sup data-note> needs the data-note-id read gave it, naming its note in <aside data-notes="%s">`, kind)
	}
	if !inline {
		return nil, errorf("a note reference (<sup data-note>) requires a paragraph")
	}
	return []ev{emptyEv("note-ref", []tagAttr{valued("kind", kind), valued("id", id)})}, nil
}

// newNoteMark lowers <opaque data-kind="note-mark"> without data-ref in
// a note of an <aside data-notes>: the mark of a new note (ruling B33),
// which has nothing of the input to name. It is a placeholder atom with
// no address, which the note writer drops where it opens the note's
// first paragraph and refuses anywhere else.
func newNoteMark(inline bool) ([]ev, error) {
	if !inline {
		return nil, errorf("a note mark (<opaque data-kind=\"note-mark\">) requires a paragraph")
	}
	return []ev{emptyEv("opaque", []tagAttr{valued("data-kind", "note-mark")})}, nil
}

// notes lowers read's <aside data-notes>: each of its <div
// data-note-body data-note-id> children is a note event around the
// note's blocks. The <aside data-box> read writes after a note holding a
// text box is passed over.
func (l *lower) notes(n *htmlx.Node, inline bool) ([]ev, error) {
	if inline {
		return nil, errorf("<aside> is block content, not inline content")
	}
	if l.inNotes {
		return nil, errorf("<aside data-notes> inside a note")
	}
	if hasAttr(n, "data-box") {
		return nil, errorf("<aside data-box> shows the text of a text box, which html cannot write; edit an existing box's paragraphs by their ids")
	}
	kind, _ := n.Attr("data-notes") // checked below
	if kind != "footnote" && kind != "endnote" {
		return nil, errorf(`<aside> holds read's notes: data-notes="footnote" or "endnote", not %q`, kind)
	}
	l.inNotes = true
	defer func() { l.inNotes = false }()
	out := []ev{openEv("notes", []tagAttr{valued("kind", kind)})}
	for _, c := range n.Kids {
		if c.Tag == "" {
			if strings.TrimSpace(c.Text) != "" {
				return nil, errorf("text directly inside <aside data-notes>; each note is a <div data-note-body>")
			}
			continue
		}
		if c.Tag == "aside" && hasAttr(c, "data-box") {
			continue // a text box of the note, whose placeholder keeps it
		}
		body, _ := c.Attr("data-note-body") // checked below
		id, hasID := c.Attr("data-note-id")
		if c.Tag != "div" || body != kind || !hasID || id == "" {
			return nil, errorf(`<aside data-notes="%s"> holds one <div data-note-body="%s" data-note-id="N"> per note, not <%s>`, kind, kind, c.Tag)
		}
		evs, err := l.node(c, false)
		if err != nil {
			return nil, err
		}
		out = append(out, openEv("note", []tagAttr{valued("id", id)}))
		out = append(out, evs...)
		out = append(out, closeEv("note"))
	}
	return append(out, closeEv("notes")), nil
}
