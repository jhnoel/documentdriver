package ops

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/text"
)

// followAnimations runs write, which replaces the paragraphs of h's text,
// and makes the slide's animations that name paragraphs of it by index
// follow the ones write kept. Where they went is certain or nothing
// changes (text.Moves, edit.Handle.MoveParagraphTargets): the versions of
// an object in mc:AlternateContent must agree on it too.
func followAnimations(h *edit.Handle, write func() error) error {
	targets := h.ParagraphTargets()
	if len(targets) == 0 {
		return write()
	}
	before := paraKeys(h)
	if err := write(); err != nil {
		return err
	}
	after := paraKeys(h)
	moves := text.Moves(before[0], after[0])
	for i := 1; i < len(before); i++ {
		if !slices.Equal(text.Moves(before[i], after[i]), moves) {
			return nil
		}
	}
	return h.MoveParagraphTargets(targets, moves)
}

// paraKeys returns the paragraph keys (text.ParaKeys) of each branch.
func paraKeys(h *edit.Handle) [][]string {
	out := make([][]string, h.Branches())
	for i := range out {
		out[i] = text.ParaKeys(h.TextBody(i), h.Rels())
	}
	return out
}
