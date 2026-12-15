package view

import (
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// fieldNoInstruction is the note a field with no instruction text gives
// at its paragraph: read leaves its data-field out rather than show it
// empty.
const fieldNoInstruction = "a field has no instruction text (neither w:instrText nor w:delInstrText), so its data-field is left out"

// fieldInstructions maps each complex field's begin fldChar in the group to
// its trimmed instruction: the concatenation, in document order, of the
// instruction texts view v shows before the field's separate or end.
// Those are its w:instrText (in the final view, only those not inside a
// deletion) and, for a field whose begin is tracked-deleted, its
// w:delInstrText: the markup and original views show such a field, the
// final view never opens it. Nested fields attach text to the innermost
// open field.
func fieldInstructions(group []*tree.Node, v View) map[*tree.Node]string {
	type open struct {
		begin   *tree.Node
		instr   strings.Builder
		code    bool
		deleted bool
	}
	out := map[*tree.Node]string{}
	var stack []*open
	for _, p := range group {
		p.Walk(func(n *tree.Node) bool {
			if n == p {
				return true
			}
			var top *open
			if len(stack) > 0 && stack[len(stack)-1].code {
				top = stack[len(stack)-1]
			}
			switch {
			case model.IsW(n, "fldChar"):
				switch model.AttrOr(n, "fldCharType") {
				case "begin":
					stack = append(stack, &open{begin: n, code: true, deleted: inDeletion(n, p)})
				case "separate":
					if len(stack) > 0 {
						stack[len(stack)-1].code = false
					}
				case "end":
					if len(stack) > 0 {
						top := stack[len(stack)-1]
						stack = stack[:len(stack)-1]
						out[top.begin] = rustTrim(top.instr.String())
					}
				}
			case model.IsW(n, "instrText"):
				if top != nil && (v != Final || !inDeletion(n, p)) {
					top.instr.WriteString(model.TextContent(n))
				}
			case model.IsW(n, "delInstrText"):
				if top != nil && top.deleted {
					top.instr.WriteString(model.TextContent(n))
				}
			}
			return true
		})
	}
	for _, s := range slices.Backward(stack) {
		out[s.begin] = rustTrim(s.instr.String())
	}
	return out
}

// inDeletion reports whether n is inside a deletion wrapper (w:del or
// w:moveFrom) of paragraph p. The walk goes up at most to p.
func inDeletion(n, p *tree.Node) bool {
	for a := n.Parent(); a != nil && a != p; a = a.Parent() {
		if model.IsRevDel(a) {
			return true
		}
	}
	return false
}

// fieldAttr is the data-field attribute of a field span whose instruction
// is instr, in paragraph p. A field with no instruction text has none:
// read leaves the fact out with a note at the paragraph rather than show
// an empty instruction.
func (c *partCtx) fieldAttr(instr string, p *tree.Node) string {
	if instr != "" {
		return ` data-field="` + escapeAttr(instr) + `"`
	}
	at := "document"
	if id, ok := c.paraIDs[p]; ok {
		at = id.ID
	}
	c.r.pkg.Note(at, fieldNoInstruction)
	return ""
}
