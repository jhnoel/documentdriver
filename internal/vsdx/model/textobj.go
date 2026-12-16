package model

import (
	"slices"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/text"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// textOf sets HTML, Text and HasText from the Text the shape shows
// (inherit.Text), parsed by text.Parse, formatted by formats (the
// shape's effective rows, whichever sheet owns the Text) and rendered
// by text.Render, with the html origin. A cp or pp marker naming a row
// no sheet of the shape's chain stores is noted (missingRowNotes): its
// format is left out, not defaulted. Chunk M2c.
func textOf(o *Object, r *inherit.Resolver, s *inherit.Shape) {
	textOfInto(o, r, s, &text.Formats{})
}

// textOfInto is textOf building the formats in form (formatsInto),
// which a page walk reuses for every shape.
func textOfInto(o *Object, r *inherit.Resolver, s *inherit.Shape, form *text.Formats) {
	if o == nil {
		return
	}
	o.HTML, o.Text, o.HasText = "", "", false
	delete(o.Origins, "html")
	node, origin := r.Text(s)
	if node == nil {
		return
	}
	body, _ := text.Parse(node)
	have := formatsInto(r, s, form)
	o.HTML = text.Render(body, *form, o.ID)
	o.Text = text.Plain(body)
	o.HasText = true
	setOrigin(o, "html", origin)
	o.Omitted = append(o.Omitted, missingRowNotes(body, *form, have)...)
}

// missingRowNotes returns one omission on html for each Character or
// Paragraph row IX that a cp or pp marker of body names and no sheet
// of the shape's chain stores (neither a key of form nor in have, the
// style-only rows), in the order the text names them, each once.
func missingRowNotes(body text.Body, form text.Formats, have formatRows) []Omission {
	var out []Omission
	var seenChar, seenPara []int
	for _, p := range body.Paras {
		if _, ok := form.Para[p.PP]; !ok && p.PP >= 0 && !slices.Contains(have.para, p.PP) && !slices.Contains(seenPara, p.PP) {
			seenPara = append(seenPara, p.PP)
			out = append(out, missingRowNote(vsd.SectionParagraph, p.PP))
		}
		for _, run := range p.Runs {
			if _, ok := form.Char[run.CP]; !ok && run.CP >= 0 && !slices.Contains(have.char, run.CP) && !slices.Contains(seenChar, run.CP) {
				seenChar = append(seenChar, run.CP)
				out = append(out, missingRowNote(vsd.SectionCharacter, run.CP))
			}
		}
	}
	return out
}

// missingRowNote returns the omission on html for row ix of section,
// which the text names and no sheet stores.
func missingRowNote(section string, ix int) Omission {
	return Omission{Prop: "html", Reason: section + " row " + strconv.Itoa(ix) + " the text names is not stored: its format is not shown"}
}
