package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// CommentDelete is comment.delete (docxdriver's comment_delete).
type CommentDelete struct {
	At CommentAddress `json:"at" doc:"The comment (comment:N): it goes with every reply in its thread."`
}

// opCommentDelete is comment.delete's entry in the operation table.
var opCommentDelete = OpDef{
	Name: "comment.delete", New: func() Spec { return &CommentDelete{} },
	Rules: commentAtRules[CommentDelete](`{"op":"comment.delete","at":"comment:"}`), Track: Untracked, Direct: Same,
}

// Run deletes a comment thread (comments.rs delete_comment_typed): the
// comment and every reply chained to it, from each comment part that
// exists, and their range markers and reference runs from every story
// (docxdriver strips the body's only). The runs an earlier comment.add
// of the plan split for a comment of the thread are put back as the
// input had them when nothing else changed their paragraph (unsplit).
// Comments are not tracked, so both change modes write the same.
func (o *CommentDelete) Run(env *Env) error {
	if err := env.existingCommentParts(); err != nil {
		return err
	}
	root, err := env.comment(o.At)
	if err != nil {
		return err
	}
	thread, err := env.WS.CommentThread(root)
	if err != nil {
		return err
	}
	ids := map[string]bool{}
	for _, c := range thread {
		ids[c.ID] = true
	}
	anchors, err := env.anchors(ids)
	if err != nil {
		return err
	}
	for _, a := range anchors {
		h := env.editor(a.part, a.n)
		for _, n := range anchorNodes(a.n, ids) {
			if err := h.RemoveNode(n); err != nil {
				return err
			}
		}
	}
	if err := env.WS.RemoveComments(thread); err != nil {
		return err
	}
	for _, c := range thread {
		if err := env.unsplit(c.ID); err != nil {
			return err
		}
	}
	return nil
}

// anchorNodes returns the nodes to remove for anchor n of the comments
// whose ids are listed: n itself, a range marker or a run that holds
// nothing else than its properties and their references; of a run with
// other content (text, another comment's reference) the references alone.
func anchorNodes(n *tree.Node, ids map[string]bool) []*tree.Node {
	if !model.IsW(n, "r") {
		return []*tree.Node{n}
	}
	var refs []*tree.Node
	other := false
	for c := range n.ElementsSeq() {
		switch {
		case model.IsW(c, "commentReference") && ids[model.AttrOr(c, "id")]:
			refs = append(refs, c)
		case !model.IsW(c, "rPr"):
			other = true
		}
	}
	if other {
		return refs
	}
	return []*tree.Node{n}
}
