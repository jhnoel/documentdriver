package ops

import (
	"errors"
	"maps"
	"slices"
	"strconv"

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
	Name: "paragraph.delete", Oracle: "delete_paragraphs", New: func() Spec { return &DeleteParagraphs{} },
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
// paragraph's mark (rulings R2, R9).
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
	// A join in the body moves its address through the workspace
	// (env.join); a header's or footer's paragraphs are addressed by their
	// stored ids, which the join itself carries, as revision.accept
	// settles a header.
	env.Rev.SetJoin(func(h *core.Handle, survivor, absorbed *tree.Node) error {
		if h.Part() != main {
			return nil
		}
		return env.join(h, survivor, absorbed)
	})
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
		if _, err := env.Rev.DeleteParagraphs(h, ps); err != nil {
			return err
		}
	}
	return nil
}
