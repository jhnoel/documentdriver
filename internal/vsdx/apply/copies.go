package apply

import (
	"fmt"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/integrity"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// copyPairs returns, for the page parts among parts, every Shape the
// plan made as a copy (object.duplicate) that is still in the page,
// mapped to the shape of the input it was copied from: the edit core's
// provenance (SourceOf), followed through copies of copies to an
// element the plan did not create. The gate budgets a copy's findings
// by its source's in the input (ruling C17).
//
// The source is taken to be in the copy's part: the core copies a
// shape only within its page (edit.DuplicateShape), and a source a
// later operation deleted is no longer in any tree to say otherwise.
// A copy whose source is a shape the plan created fresh, or whose
// source or own ID does not parse, is left out, so its findings are
// judged as the tool's own.
func copyPairs(ws *edit.Workspace, parts []string) (map[integrity.ShapeRef]integrity.ShapeRef, error) {
	core := ws.Core()
	var out map[integrity.ShapeRef]integrity.ShapeRef
	for _, part := range parts {
		pt, err := ws.Package().Part(part)
		if err != nil {
			continue // deleted by the plan
		}
		ct, err := pt.ContentType()
		if err != nil || ct != ctypes.CTMsVisioPage {
			continue
		}
		created, err := core.CreatedIn(part)
		if err != nil {
			return nil, fmt.Errorf("apply: copies in %s: %w", part, err)
		}
		key := opc.PartKey(part)
		for _, top := range created {
			top.Walk(func(n *tree.Node) bool {
				if n.Kind() != tree.ElementNode || n.Local() != vsd.ElemShape || !vsd.IsMain(n.Space()) {
					return true
				}
				src := inputSource(ws, n)
				cid, ok1 := shapeID(n)
				sid, ok2 := shapeID(src)
				if src == nil || !ok1 || !ok2 {
					return true
				}
				if out == nil {
					out = map[integrity.ShapeRef]integrity.ShapeRef{}
				}
				out[integrity.ShapeRef{Part: key, ID: cid}] = integrity.ShapeRef{Part: key, ID: sid}
				return true
			})
		}
	}
	return out, nil
}

// inputSource returns the element of the input that n was copied from,
// following copies of copies, or nil when n is not a copy or its chain
// ends at an element the plan created fresh. The walk stops at a
// repeated element, so a cycle (never recorded by the core) gives nil.
func inputSource(ws *edit.Workspace, n *tree.Node) *tree.Node {
	core := ws.Core()
	seen := map[*tree.Node]bool{n: true}
	for s := core.SourceOf(n); s != nil && !seen[s]; s = core.SourceOf(s) {
		if !core.Created(s) {
			return s
		}
		seen[s] = true
	}
	return nil
}

// shapeID returns the ID attribute of Shape element n, or false when n
// is nil or the ID is absent or not a 32-bit unsigned number.
func shapeID(n *tree.Node) (uint32, bool) {
	if n == nil {
		return 0, false
	}
	raw, ok := n.Attr("ID")
	if !ok {
		return 0, false
	}
	id, err := strconv.ParseUint(raw, 10, 32)
	return uint32(id), err == nil
}

// carriedHazards returns the hazards of the findings carried into
// copies: each on the copy's output address, its detail the finding's
// and the input shape it was copied from, new false (ruling C17).
func carriedHazards(carried []integrity.Carried) []plan.Hazard {
	out := make([]plan.Hazard, 0, len(carried))
	for _, c := range carried {
		out = append(out, plan.Hazard{
			Kind:   c.Kind,
			ID:     c.At,
			Detail: c.Detail + "; copied from " + c.Source + ", which has it in the input",
		})
	}
	return out
}
