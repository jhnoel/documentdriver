package edit

import (
	"fmt"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// NotesBody returns the address of the body placeholder of a notes slide
// part (the one p:sp directly in its p:cSld/p:spTree whose p:ph type is
// body, as derive.PlaceholdersOf finds it for the read model), and how
// many such placeholders the part has; the address is zero unless there
// is exactly one. Target on the address declares the placeholder, so
// its text may change and nothing else in the part.
func (w *Workspace) NotesBody(part string) (Ref, int, error) {
	_, st, err := w.spTree(part)
	if err != nil {
		return Ref{}, 0, err
	}
	bodies := derive.PlaceholdersOf(st, "body")
	if len(bodies) != 1 {
		return Ref{}, len(bodies), nil
	}
	raw := objectID(bodies[0])
	ord := 0
	walkProjected(st, func(e *tree.Node) bool {
		if objectID(e) == raw {
			ord++
		}
		return e != bodies[0]
	})
	if raw == "" {
		return Ref{}, 1, fmt.Errorf("edit: %s: the body placeholder has no p:cNvPr id", part)
	}
	return Ref{part: part, id: raw, ord: ord}, 1, nil
}
