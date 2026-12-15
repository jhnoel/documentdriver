package view

import "strings"

// noteRefAttr is the attribute every note reference of the markup
// carries (<sup data-note="footnote" data-note-id="N">): markup without
// it references no note.
const noteRefAttr = `data-note="`

// noteIndex finds the note bodies of a render's asides (Rendered.Notes)
// by kind and id, for withNotes. A body's markup is put through the
// render's form when first asked for, once.
type noteIndex struct {
	r    *Rendered
	form func(string) string
	// at is each note's index in r.Notes, by kind and its id as the
	// markup's attributes write it (escapeAttr).
	at map[[2]string]int
	// body is each note's markup through form, by index in r.Notes,
	// once asked for.
	body map[int]string
}

// newNoteIndex indexes the note bodies of r, whose markup form turns
// into the agent form (the identity for an agent render).
func newNoteIndex(r *Rendered, form func(string) string) *noteIndex {
	x := &noteIndex{r: r, form: form, at: make(map[[2]string]int, len(r.Notes)), body: map[int]string{}}
	for i, n := range r.Notes {
		x.at[[2]string{n.Kind, escapeAttr(n.ID)}] = i
	}
	return x
}

// withNotes returns markup followed by the asides read writes after the
// sections, cut to the notes markup references (ruling B43): for each
// kind with such a note, a line <aside data-notes="kind"> holding those
// notes' bodies (<div data-note-body>) in the order read shows them,
// each once. A reference to a note read shows no body of adds nothing;
// markup that references no shown note is returned as it is.
func (x *noteIndex) withNotes(markup string) string {
	if len(x.r.Notes) == 0 || !strings.Contains(markup, noteRefAttr) {
		return markup
	}
	var refs []int
	for _, t := range scanTags(markup) {
		if t.name != "sup" {
			continue
		}
		var kind, id string
		var hasKind, hasID bool
		for _, a := range t.attrs {
			switch a.name {
			case "data-note":
				kind, hasKind = a.value, true
			case "data-note-id":
				id, hasID = a.value, true
			}
		}
		if i, ok := x.at[[2]string{kind, id}]; ok && hasKind && hasID {
			refs = append(refs, i)
		}
	}
	if len(refs) == 0 {
		return markup
	}
	shown := make([]bool, len(x.r.Notes))
	for _, i := range refs {
		shown[i] = true
	}
	var b strings.Builder
	b.WriteString(markup)
	kind := ""
	for i, n := range x.r.Notes {
		if !shown[i] {
			continue
		}
		if n.Kind != kind {
			if kind != "" {
				b.WriteString("</aside>")
			}
			kind = n.Kind
			b.WriteString("\n<aside data-notes=\"" + kind + "\">")
		}
		body, done := x.body[i]
		if !done {
			body = x.form(x.r.HTML[n.Start:n.End])
			x.body[i] = body
		}
		b.WriteString(body)
	}
	b.WriteString("</aside>")
	return b.String()
}
