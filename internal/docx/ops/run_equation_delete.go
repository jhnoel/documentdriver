package ops

import (
	"errors"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/model"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// DeleteEquation is equation.delete (docxdriver's delete_equation).
type DeleteEquation struct {
	At EquationAddress `json:"at"`
}

// opEquationDelete is equation.delete's entry in the operation table.
var opEquationDelete = OpDef{
	Name: "equation.delete", New: func() Spec { return &DeleteEquation{} },
	Rules: deleteEquationRules,
}

// Run deletes an equation that stands directly in its paragraph
// (equations.rs delete): the author's w:del around it in track mode,
// removed in direct mode (the Reviser accepts the deletion). An equation
// that is all its paragraph holds takes the paragraph with it, as
// paragraph.delete of that paragraph does (soleContent): the equation's
// w:del alone leaves an empty paragraph when the deletion is accepted.
func (o *DeleteEquation) Run(env *Env) error {
	h, p, eq, id, n, err := env.equationTarget(o.At, "equation.delete", "deleting")
	if err != nil {
		return err
	}
	ref := id + "/equation:" + strconv.Itoa(n)
	if env.soleContent(p, eq) {
		err := (&DeleteParagraphs{At: []ParagraphAddress{o.At.Paragraph}}).Run(env)
		if r, ok := errors.AsType[*Rejection](err); ok {
			r.Field = "at"
		}
		if err != nil {
			return err
		}
		env.Deleted = append(env.Deleted, ref)
		return nil
	}
	if err := env.Rev.Delete(h, []*tree.Node{eq}); err != nil {
		return err
	}
	env.Deleted = append(env.Deleted, ref)
	return nil
}

// soleContent reports whether equation eq is all that paragraph p holds
// (its only element besides its properties) and p is a paragraph
// paragraph.delete takes: a top-level paragraph of the body, a header
// or a footer. Then equation.delete deletes the paragraph. A paragraph
// with any other content, or one in a table cell, a text box or a note,
// keeps its paragraph. In track mode what the author has already deleted
// is not content: direct mode has removed it by then (R9).
func (env *Env) soleContent(p, eq *tree.Node) bool {
	par := p.Parent()
	if !model.IsW(par, "body") && !model.IsW(par, "hdr") && !model.IsW(par, "ftr") {
		return false
	}
	for _, c := range p.Elements() {
		if c == eq || model.IsW(c, "pPr") {
			continue
		}
		if env.Mode == ModeTrack && model.IsW(c, "del") && model.AttrOr(c, "author") == env.Author {
			continue
		}
		return false
	}
	return true
}
