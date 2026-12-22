package ops

import (
	"errors"
	"maps"
	"slices"
	"strconv"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// DeleteParagraphs is paragraph.delete (docxdriver's delete_paragraphs).
type DeleteParagraphs struct {
	At []ParagraphAddress `json:"at"`
}

// opParagraphDelete is paragraph.delete's entry in the operation table.
var opParagraphDelete = OpDef{
	Name: "paragraph.delete", New: func() Spec { return &DeleteParagraphs{} },
	Rules: deleteParagraphsRules,
}

// topLevel reports whether p is a paragraph of the body story itself
// (is_top_level_body_paragraph): not inside a table, a text box, a
// content control or an embedded object.
func topLevel(p, body *tree.Node) bool {
	for c := p.Parent(); c != nil; c = c.Parent() {
		if c == body {
			return true
		}
		for _, l := range []string{"tbl", "tc", "txbxContent", "sdt", "drawing", "object"} {
			if model.IsW(c, l) {
				return false
			}
		}
	}
	return false
}

// Run deletes the paragraphs (typed.rs delete_paragraphs_typed): targets
// resolve against the document as earlier operations left it, then go in
// document order without repeats, story by story (the body first, then
// headers and footers by part name). The revision core does the deletion
// (revise.Reviser.DeleteParagraphs); direct mode accepts exactly what it
// authored, joining through the workspace. A header's or footer's last
// paragraph keeps its mark, as the body's does: the story is left with
// an empty paragraph. In direct mode a paragraph wholly made by the plan
// is first given back the form track mode gives it (markPlanMade), so it
// goes as it does there: removed outright, never taking the previous
// paragraph's mark (rulings R2, R9). A last paragraph that takes the
// previous paragraph's mark takes its mark run properties too
// (adoptMark); joins in every story move the identity by the one rule
// (ruling B37).
func (o *DeleteParagraphs) Run(env *Env) error {
	main, x, err := env.Main()
	if err != nil {
		return err
	}
	body := x.Body()
	if body == nil {
		return reject("not_found", "at", "the document has no body")
	}
	type target struct {
		p     *tree.Node
		id    string
		field string // at[i], the address that named it
	}
	byPart := map[string][]target{}
	roots := map[string]*tree.Node{main: body}
	for i, at := range o.At {
		field := "at[" + strconv.Itoa(i) + "]"
		part, p, id, err := env.storyParagraph(at, storyChrome, "paragraph.delete")
		if err != nil {
			if r, ok := errors.AsType[*Rejection](err); ok {
				r.Field = field
			}
			return err
		}
		if part == main {
			if !topLevel(p, body) {
				return reject("operation_failed", field, "blocked in paragraph %s: the paragraph is not a top-level paragraph of the body — paragraph.delete targets top-level paragraphs of the body, headers and footers; table cells, text boxes and other embedded scopes are outside it", id)
			}
		} else {
			root := p
			for root.Parent() != nil && root.Parent().Kind() == tree.ElementNode {
				root = root.Parent()
			}
			if !topLevel(p, root) {
				return reject("operation_failed", field, "blocked in paragraph %s: the paragraph is not a top-level paragraph of its header or footer — paragraph.delete targets top-level paragraphs; table cells, text boxes and other embedded scopes are outside it", id)
			}
			roots[part] = root
		}
		byPart[part] = append(byPart[part], target{p, id, field})
	}
	// A join in any story moves its identity through the workspace
	// (env.join), by the one rule (ruling B37).
	env.Rev.SetJoin(env.join)
	parts := slices.Sorted(maps.Keys(byPart))
	if i := slices.Index(parts, main); i > 0 {
		parts = append(append([]string{main}, parts[:i]...), parts[i+1:]...)
	}
	for _, part := range parts {
		targets := byPart[part]
		order := map[*tree.Node]int{}
		root := roots[part]
		if part != main {
			root.Walk(func(n *tree.Node) bool {
				if model.IsW(n, "p") {
					order[n] = len(order)
				}
				return true
			})
		} else {
			for i, p := range x.AllParagraphs() {
				order[p] = i
			}
		}
		slices.SortStableFunc(targets, func(a, b target) int { return order[a.p] - order[b.p] })
		targets = slices.CompactFunc(targets, func(a, b target) bool { return a.p == b.p })
		h := env.Story(part, root)
		ps := make([]*tree.Node, len(targets))
		for i, t := range targets {
			ps[i] = t.p
			if env.Rev.Mode() == revise.Direct && planMade(env.WS.Core(), t.p) {
				if err := markPlanMade(env.Rev, h, t.p); err != nil {
					return err
				}
			}
			if err := revise.ContentBlocker(t.p); err != nil && !env.Rev.OwnParagraph(t.p) {
				return refuseAt("operation_failed", t.field, "blocked in paragraph "+t.id+": its content cannot be deleted", deletionFault(err))
			}
		}
		d, err := env.Rev.DeleteParagraphs(h, ps)
		if err != nil {
			return err
		}
		for _, a := range d.Adopted {
			if err := adoptMark(env.Rev, h, a.Target, a.Source); err != nil {
				return err
			}
		}
	}
	return nil
}

// markRevisions are the children of a paragraph mark's w:rPr that are
// not its formatting: the mark's own revision and its property record.
var markRevisions = []string{"ins", "del", "moveFrom", "moveTo", "rPrChange"}

// markFormatting returns the formatting children of paragraph p's mark
// run properties (w:pPr/w:rPr), its revisions left out (markRevisions).
func markFormatting(p *tree.Node) []*tree.Node {
	ppr := model.ChildW(p, "pPr")
	if ppr == nil {
		return nil
	}
	rpr := model.ChildW(ppr, "rPr")
	if rpr == nil {
		return nil
	}
	var out []*tree.Node
	for _, c := range rpr.Elements() {
		if !slices.ContainsFunc(markRevisions, func(l string) bool { return model.IsW(c, l) }) {
			out = append(out, c)
		}
	}
	return out
}

// adoptMark completes a tail deletion's adoption (revise.Adoption):
// tail, the deleted last paragraph of its story, took prev's paragraph
// mark and its paragraph properties (revise.Reviser.AdoptProperties);
// it takes prev's mark run properties too, its own recorded in a
// w:rPrChange (ruling B37: what remains has the previous paragraph's
// content and properties, and P's mark formatting is not swapped for
// L's). Accepting leaves exactly prev's mark formatting; rejecting
// restores tail's. Nothing changes when the two are already the same.
func adoptMark(r *revise.Reviser, h *core.Handle, tail, prev *tree.Node) error {
	want, have := markFormatting(prev), markFormatting(tail)
	same := len(want) == len(have)
	for i := 0; same && i < len(want); i++ {
		same = string(want[i].Bytes()) == string(have[i].Bytes())
	}
	if same {
		return nil
	}
	ppr, err := h.EnsureIn(tail, docxedit.W("pPr"))
	if err != nil {
		return err
	}
	rpr, err := h.EnsureIn(ppr, docxedit.W("rPr"))
	if err != nil {
		return err
	}
	_, err = r.Property(h, rpr, func() error {
		for _, c := range have {
			if err := h.RemoveNode(c); err != nil {
				return err
			}
		}
		for _, c := range want {
			cp, err := h.Workspace().Copy(c)
			if err != nil {
				return err
			}
			// A child the schema table does not list (a w14 text effect)
			// follows the ones before it, ahead of the change record.
			err = h.PlaceNew(rpr, cp)
			if errors.Is(err, core.ErrNotAChild) {
				err = h.PlaceUnlisted(rpr, cp, docxedit.W("rPrChange"))
			}
			if err != nil {
				return err
			}
		}
		return nil
	})
	return err
}
