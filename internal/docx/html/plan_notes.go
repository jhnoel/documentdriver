package html

import (
	"regexp"
	"strings"

	"github.com/jhnoel/documentdriver/internal/htmlx"
)

// Notes in plan HTML (paragraph.insert and paragraph.replace; ruling
// B11): a plan takes read's form of a note, as create does. The
// reference is <sup data-note="footnote" data-note-id="N"> in the
// paragraph, with no data-ref (a <sup data-note> with read's data-ref is
// a placeholder for an existing note), and the note's paragraphs are in
// a trailing <aside data-notes="footnote"> of the same html value, one
// <div data-note-body data-note-id="N"> per note, after the paragraph's
// content. SplitNotes takes the asides off a value, ParseFragmentNoteRefs
// parses its content and ParseNotes its asides.

// asideTag matches an <aside> start tag's opening, in any case.
var asideTag = regexp.MustCompile(`(?i)<aside[\s/>]`)

// SplitNotes splits a paragraph's html value into its content and the
// <aside data-notes> elements that follow it, as read writes notes after
// the content they belong to; asides is "" when there are none. An aside
// followed by other content is refused. A value that is not HTML a
// fragment parse accepts is returned whole as content, for the content's
// parse to refuse.
func SplitNotes(input string) (content, asides string, err error) {
	if document(input) {
		return input, "", nil
	}
	root, perr := htmlx.ParseHTML(input, htmlx.Options{SelfClosing: emptyMarkers, Strict: true, Aside: true})
	if perr != nil {
		return input, "", nil
	}
	seen := false
	for _, k := range root.Kids {
		switch {
		case k.Tag == "aside":
			seen = true
		case seen && (k.Tag != "" || strings.TrimSpace(k.Text) != ""):
			return "", "", errorf("<aside data-notes> comes after the paragraph's content, as read shows it: nothing but notes may follow it")
		}
	}
	if !seen {
		return input, "", nil
	}
	// The first aside start tag is the first top-level aside: one inside
	// content would not be top-level, and markup in an attribute value
	// or a raw text element is refused by the parses of the two halves.
	at := asideTag.FindStringIndex(input)
	if at == nil {
		return input, "", nil
	}
	return input[:at[0]], input[at[0]:], nil
}

// ParseFragmentNoteRefs is ParseFragment for a paragraph whose html may
// carry notes in read's form: a <sup data-note data-note-id> without
// data-ref is a reference to a new note (an AtomNote with NoteID), whose
// content the value's <aside data-notes> holds (ParseNotes).
func ParseFragmentNoteRefs(input string, eq LatexToOMML) ([]Item, error) {
	root, err := parseHTML(input, false)
	if err != nil {
		return nil, err
	}
	l := &lower{eq: eq, planNotes: true}
	evs, err := l.children(root, false)
	if err != nil {
		return nil, err
	}
	return parseEvents(evs)
}

// ParseNotes parses the <aside data-notes> elements SplitNotes took off
// a paragraph's html into their notes, in order, each with its content
// as blocks (or its dialect error). Anything but an aside is refused.
func ParseNotes(asides string, eq LatexToOMML) ([]Note, error) {
	root, err := htmlx.ParseHTML(asides, htmlx.Options{SelfClosing: emptyMarkers, Strict: true, Aside: true})
	if err != nil {
		return nil, htmlError("invalid HTML: ", err)
	}
	// A note is lowered as create lowers read's notes (document HTML).
	l := &lower{eq: eq, document: true}
	var notes []Note
	for _, k := range root.Kids {
		if k.Tag == "" && strings.TrimSpace(k.Text) == "" {
			continue
		}
		if k.Tag != "aside" {
			return nil, errorf("<aside data-notes> comes after the paragraph's content, as read shows it: nothing but notes may follow it")
		}
		if err := checkAttrs(k, true); err != nil {
			return nil, err
		}
		evs, err := l.notes(k, false)
		if err != nil {
			return nil, err
		}
		taken, _ := takeNotes(evs[0], evs[1:])
		notes = append(notes, taken...)
	}
	return notes, nil
}
