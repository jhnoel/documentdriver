package html

import (
	"strings"
	"unicode"
)

// Document HTML (docx create): docxdriver lowers it into the dialect and
// splits that string into sections and leading header/footer slots
// (build.rs parse_create_sections) before parsing each piece. The same
// split is made here over the event stream. Compiling the pieces into
// WordprocessingML stays with the build port; it raises Err fields in
// docxdriver's order: each slot's as the split meets it, then each body's.

// Chrome is a header or footer slot authored at the start of a section.
type Chrome struct {
	Scope string // "hdr" or "ftr"
	Kind  string // "default", "first" or "even"
	Items []Item // empty for an empty slot
	Err   error  // the slot's dialect error, if any
}

// Section is one section of document HTML.
type Section struct {
	TitlePage bool // <section first-page>
	Slots     []Chrome
	Body      []Item
	BodyErr   error // the body's dialect error, if any
	// BodyBlank reports a body with no content at all (whitespace only).
	BodyBlank bool
}

// Note is one note of read's <aside data-notes>: its kind, its id (the
// data-note-id its references carry) and its content as blocks.
type Note struct {
	Endnote bool
	ID      string
	Items   []Item
	Err     error // the note's dialect error, if any
}

// ParseDocument is ParseDocumentNotes for a caller that takes no notes:
// a document holding <aside data-notes> is refused.
func ParseDocument(input string, eq LatexToOMML) ([]Section, error) {
	sections, notes, err := ParseDocumentNotes(input, eq)
	if err == nil && len(notes) > 0 {
		return nil, errorf("<aside data-notes> is not accepted here")
	}
	return sections, err
}

// ParseDocumentNotes lowers document HTML and splits it into sections and
// the notes of its <aside data-notes> elements, in document order. A
// lowering error fails the whole document; the dialect errors of each
// piece are returned with the piece.
func ParseDocumentNotes(input string, eq LatexToOMML) ([]Section, []Note, error) {
	evs, err := lowerHTML(input, true, eq)
	if err != nil {
		return nil, nil, err
	}
	var notes []Note
	var sections []Section
	var cur Section
	var body []ev
	sawMarker := false
	push := func() {
		cur.Body, cur.BodyErr = parseEventsIn(body, true)
		cur.BodyBlank = blank(body)
		sections = append(sections, cur)
		cur, body = Section{}, nil
	}
	rest := trimEvents(evs, unicode.IsSpace, false)
	for {
		rest = trimEvents(rest, unicode.IsSpace, false)
		if len(rest) == 0 {
			break
		}
		e := rest[0]
		if e.kind == evOpen && e.name == "section" {
			title := hasTagAttr(e.attrs, "first-page")
			rest = rest[1:]
			if len(body) > 0 || len(cur.Slots) > 0 || sawMarker || cur.TitlePage {
				push()
			}
			cur.TitlePage = title
			sawMarker = true
			continue
		}
		if e.kind == evOpen && (e.name == "header" || e.name == "footer") {
			end := len(rest)
			for i := 1; i < len(rest); i++ {
				if rest[i].kind == evClose && rest[i].name == e.name {
					end = i
					break
				}
			}
			if end == len(rest) {
				return nil, nil, errorf("unclosed <%s>", e.name)
			}
			slot := Chrome{Scope: "hdr", Kind: "default"}
			if e.name == "footer" {
				slot.Scope = "ftr"
			}
			if hasTagAttr(e.attrs, "first") {
				slot.Kind = "first"
			} else if hasTagAttr(e.attrs, "even") {
				slot.Kind = "even"
			}
			inner := trimEvents(trimEvents(rest[1:end], isNewline, false), isNewline, true)
			slot.Items, slot.Err = parseEvents(inner)
			cur.Slots = append(cur.Slots, slot)
			rest = rest[end+1:]
			continue
		}
		if e.kind == evOpen && e.name == "notes" {
			var taken []Note
			taken, rest = takeNotes(e, rest[1:])
			notes = append(notes, taken...)
			continue
		}
		next := len(rest)
		for i, x := range rest {
			if x.kind == evOpen && (x.name == "section" || x.name == "notes") {
				next = i
				break
			}
		}
		chunk := trimEvents(trimEvents(rest[:next], unicode.IsSpace, false), unicode.IsSpace, true)
		if len(chunk) > 0 {
			if len(body) > 0 {
				body = append(body, textEv("\n"))
			}
			body = append(body, chunk...)
		}
		rest = rest[next:]
	}
	push()
	if len(sections) == 1 && sections[0].BodyBlank && len(sections[0].Slots) > 0 {
		sections[0].Body = []Item{{Kind: ItemParaOpen, Para: &ParaAttrs{Tag: "p"}}, {Kind: ItemParaClose}}
		sections[0].BodyErr = nil
		sections[0].BodyBlank = false
	}
	return sections, notes, nil
}

// takeNotes takes the notes of a lowered <aside data-notes> (open, then
// rest up to its close) and returns them and the events after it. The
// lowering emits the aside whole, with no aside inside it.
func takeNotes(open ev, rest []ev) ([]Note, []ev) {
	endnote := false
	for _, a := range open.attrs {
		if a.name == "kind" && a.value.V == "endnote" {
			endnote = true
		}
	}
	var notes []Note
	for len(rest) > 0 {
		e := rest[0]
		rest = rest[1:]
		if e.kind == evClose && e.name == "notes" {
			break
		}
		if e.kind != evOpen || e.name != "note" {
			continue
		}
		n := Note{Endnote: endnote}
		for _, a := range e.attrs {
			if a.name == "id" {
				n.ID = a.value.V
			}
		}
		end := 0
		for end < len(rest) && (rest[end].kind != evClose || rest[end].name != "note") {
			end++
		}
		n.Items, n.Err = parseEvents(trimEvents(trimEvents(rest[:end], unicode.IsSpace, false), unicode.IsSpace, true))
		notes = append(notes, n)
		if end < len(rest) {
			end++
		}
		rest = rest[end:]
	}
	return notes, rest
}

// isNewline reports whether r is a newline.
func isNewline(r rune) bool { return r == '\n' }

// hasTagAttr reports whether attrs contains an attribute named name.
func hasTagAttr(attrs []tagAttr, name string) bool {
	for _, a := range attrs {
		if a.name == name {
			return true
		}
	}
	return false
}

// trimEvents trims runes matching cut from the start (or, with end, the
// end) of the text at that edge of the stream, as str::trim_start_matches
// would on the serialised form.
func trimEvents(evs []ev, cut func(rune) bool, end bool) []ev {
	for len(evs) > 0 {
		i := 0
		if end {
			i = len(evs) - 1
		}
		if evs[i].kind != evText {
			return evs
		}
		var t string
		if end {
			t = strings.TrimRightFunc(evs[i].text, cut)
		} else {
			t = strings.TrimLeftFunc(evs[i].text, cut)
		}
		if t != "" {
			out := append([]ev(nil), evs...)
			out[i].text = t
			return out
		}
		if end {
			evs = evs[:i]
		} else {
			evs = evs[1:]
		}
	}
	return evs
}
