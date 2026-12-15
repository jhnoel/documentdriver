package build

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// paragraphLengths are the length attributes a paragraph's html writes,
// by element: w:spacing's (s:ST_TwipsMeasure, w:ST_SignedTwipsMeasure)
// and w:ind's (the margins and the first line's offset).
var paragraphLengths = map[string]map[string]bool{
	"spacing": {"before": true, "after": true, "line": true},
	"ind":     {"left": true, "right": true, "start": true, "end": true, "firstLine": true, "hanging": true},
}

// ParagraphLength reports whether attribute local of a paragraph
// property element named el (w:spacing, w:ind) is a length the html
// writes.
func ParagraphLength(el, local string) bool { return paragraphLengths[el][local] }

// ClassLengths writes the length attributes of n, a new w:spacing or
// w:ind the html wrote in twips (html.ParagraphPropertiesIn), in the
// form of its part's conformance class (model.NewTwips: in a Strict
// part a universal measure in points, as Word's Strict files write
// them; a Transitional part keeps the twips).
func ClassLengths(h *core.Handle, n *tree.Node) error {
	if !model.IsStrict(n) {
		return nil
	}
	for _, a := range n.Attrs() {
		local := a.Name
		if i := strings.IndexByte(local, ':'); i >= 0 {
			local = local[i+1:]
		}
		if !ParagraphLength(n.Local(), local) {
			continue
		}
		if t, ok := model.TwipsMeasure(a.Value); ok {
			if err := h.SetNodeAttr(n, a.Name, model.NewTwips(n, t)); err != nil {
				return err
			}
		}
	}
	return nil
}
