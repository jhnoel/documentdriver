package ops

import (
	"strings"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// otherIndentForms names, for each w:ind attribute an operation writes,
// the attributes that state the same indent another way: the other side
// of a first-line or hanging offset, the strict names of the margins
// (w:start, w:end) and the character-unit forms, which Word lets
// override the twips ones. Writing one form removes the others, so a
// paragraph never says two things about one indent.
var otherIndentForms = map[string][]string{
	"firstLine": {"hanging", "firstLineChars", "hangingChars"},
	"hanging":   {"firstLine", "firstLineChars", "hangingChars"},
	"left":      {"start", "leftChars", "startChars"},
	"right":     {"end", "rightChars", "endChars"},
}

// removeOtherIndentForms removes from w:ind element ind each attribute
// that states the indent local (an attribute just written) another way
// (otherIndentForms).
func removeOtherIndentForms(h *core.Handle, ind *tree.Node, local string) error {
	for _, other := range otherIndentForms[local] {
		for _, a := range ind.Attrs() {
			if a.Name == other || strings.HasSuffix(a.Name, ":"+other) {
				if err := h.RemoveNodeAttr(ind, a.Name); err != nil {
					return err
				}
				break
			}
		}
	}
	return nil
}
