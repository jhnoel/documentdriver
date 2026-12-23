package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/span"
)

// InsertText is text.insert (the contract's own; docxdriver has no counterpart).
type InsertText struct {
	At         ParagraphAddress `json:"at"`
	Select     *string          "json:\"select\" default:\"null\" doc:\"Insert just before or after this text; omitted, at the start (`before`) or end (`after`) of the paragraph.\""
	Occurrence *Whole           `json:"occurrence" default:"null"`
	Position   InsertPosition   `json:"position"`
	With       *string          `json:"with" default:"null" doc:"Plain text: a tab is \\t, a line break \\n; no U+FFFC. One of with and html."`
	HTML       *string          "json:\"html\" default:\"null\" doc:\"Instead of with: inline HTML of text, <footnote> and <endnote> elements (a <br> is a line break). Each <footnote> or <endnote>, whose content is the note's inline content, is a new note with its reference there. Text takes the run properties with's would.\""
}

// opTextInsert is text.insert's entry in the operation table.
var opTextInsert = OpDef{
	Name: "text.insert", New: func() Spec { return &InsertText{} },
	Rules: insertTextRules,
}

// Run inserts plain text at an insertion point of the paragraph's final
// view (docs/contract.md, section 6): just before or after the selected
// text, or at the start or end of the paragraph. The new text is one run
// wearing the run properties of the text before the point (else after
// it; breaks passed over, typingRPr), recorded as a tracked insertion; inside or beside the author's own
// pending insertion it joins that insertion. It is text.replace of an
// empty range: the text around the point is never rewritten, so the
// direct-mode guard of a replacement does not apply. Beside text in a
// direction wrapper the new text goes into it (anchorDirection). With html, the text
// and the references of new footnotes and endnotes (insertPieces) go in
// at the point as one insertion, the notes into their notes parts.
func (o *InsertText) Run(env *Env) error {
	t, err := env.textTargetOf(o.At)
	if err != nil {
		return err
	}
	t.beside = true
	if o.With != nil {
		if err := checkWith("with", *o.With); err != nil {
			return err
		}
	}
	var pieces []htmlPiece
	if o.HTML != nil {
		if pieces, err = insertPieces(*o.HTML); err != nil {
			return err
		}
	}
	point := 0
	if o.Select != nil {
		cs, ce, _, err := selectOne(t.p, t.id, *o.Select, o.Occurrence)
		if err != nil {
			return err
		}
		point = cs
		if o.Position == "after" {
			point = ce
		}
	} else if o.Position == "after" {
		point = len([]rune(span.Read(t.p).Text(model.Current)))
	}
	t.anchorAfter = o.Position == "after"
	if o.HTML != nil {
		return env.insertPieces(t, point, pieces, anchorField(o.Select))
	}
	err = env.editText(t, []textEdit{{point, point, *o.With, anchorField(o.Select), "with"}})
	return err
}
