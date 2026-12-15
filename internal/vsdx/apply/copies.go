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
// copies: each on the copy's output address, new (the output has an
// occurrence the input did not; ruling C21), its detail the finding's
// ending with the input shape it was copied from.
func carriedHazards(carried []integrity.Carried) []plan.Hazard {
	out := make([]plan.Hazard, 0, len(carried))
	for _, c := range carried {
		out = append(out, plan.Hazard{
			Kind:   c.Kind,
			ID:     c.At,
			Detail: c.Detail + copiedFrom(c.Source),
			New:    true,
		})
	}
	return out
}

// copiedFrom returns the detail suffix of a hazard on a copy whose
// source has the same kind in the input (ruling C21).
func copiedFrom(source string) string {
	return "; copied from " + source + ", which has it in the input"
}

// copyOrigin is where a copy came from: the page address it and its
// source are on, and the source's shape ID in the input.
type copyOrigin struct {
	page   string
	source uint32
}

// copyOrigins returns, for each copy of copies (copyPairs), its output
// address mapped to its origin. A copy on a part that is not a page of
// the drawing is left out.
func copyOrigins(ws *edit.Workspace, copies map[integrity.ShapeRef]integrity.ShapeRef) map[string]copyOrigin {
	if len(copies) == 0 {
		return nil
	}
	pageAt := pageAddrs(ws)
	out := make(map[string]copyOrigin, len(copies))
	for c, s := range copies {
		page, ok := pageAt[c.Part]
		if !ok {
			continue
		}
		out[vsd.ShapeID(page, c.ID, 1)] = copyOrigin{page: page, source: s.ID}
	}
	return out
}

// pageAddrs maps each page part of the drawing (by opc.PartKey) to the
// page's address as read gives it: its ID, with ~n for the n-th page
// sharing that ID.
func pageAddrs(ws *edit.Workspace) map[string]string {
	pages := ws.Doc().Pages
	pageAt := make(map[string]string, len(pages))
	counts := make(map[uint32]int, len(pages))
	for i := range pages {
		counts[pages[i].ID]++
		key := opc.PartKey(pages[i].Part)
		if _, seen := pageAt[key]; !seen && pages[i].Part != "" {
			pageAt[key] = vsd.PageID(pages[i].ID, counts[pages[i].ID])
		}
	}
	return pageAt
}

// createdShapes returns the output address of every Shape the plan
// made, fresh or as a copy, on the pages among parts (the edit core's
// Made: an input shape moved into a group the plan made is not one), so
// that plan.MarkNew marks every hazard on them new, even where a shape
// the plan deleted had that kind at the same address (ruling C21). As
// for copies, the address takes the shape's first occurrence of its ID
// on the page; the plan gives a shape it makes an ID the page does not
// hold.
func createdShapes(ws *edit.Workspace, parts []string) (map[string]bool, error) {
	core := ws.Core()
	var pageAt map[string]string
	out := map[string]bool{}
	for _, part := range parts {
		pt, err := ws.Package().Part(part)
		if err != nil {
			continue // deleted by the plan
		}
		ct, err := pt.ContentType()
		if err != nil || ct != ctypes.CTMsVisioPage {
			continue
		}
		// The whole page, not only core.CreatedIn: a shape made inside
		// an element the plan later removed (a copied group ungrouped)
		// is under no recorded element.
		if pageAt == nil {
			pageAt = pageAddrs(ws)
		}
		page, ok := pageAt[opc.PartKey(part)]
		if !ok {
			continue
		}
		doc, err := core.Tree(part)
		if err != nil {
			return nil, fmt.Errorf("apply: shapes made in %s: %w", part, err)
		}
		doc.Root().Walk(func(n *tree.Node) bool {
			if n.Kind() != tree.ElementNode {
				return false
			}
			if n.Local() != vsd.ElemShape || !vsd.IsMain(n.Space()) || !core.Made(n) {
				return true
			}
			if id, ok := shapeID(n); ok {
				out[vsd.ShapeID(page, id, 1)] = true
			}
			return true
		})
	}
	return out, nil
}

// markCopies applies ruling C21's detail to the read-model hazards of
// the output: a hazard on a copy (origins, by output address) whose
// source has the same kind in the input (input, as read shows it) ends
// its detail by naming that source. Whether the hazard is new is
// plan.MarkNew's, from the created shapes (createdShapes), copies
// included: one rule.
func markCopies(hazards, input []plan.Hazard, origins map[string]copyOrigin) {
	if len(origins) == 0 {
		return
	}
	for i := range hazards {
		o, ok := origins[hazards[i].ID]
		if !ok {
			continue
		}
		if src := sourceHazard(input, hazards[i].Kind, o); src != "" {
			hazards[i].Detail += copiedFrom(src)
		}
	}
}

// sourceHazard returns the address of the input hazard of kind on
// o's source shape, or "" when the source has no hazard of that kind.
func sourceHazard(input []plan.Hazard, kind string, o copyOrigin) string {
	for _, h := range input {
		if h.Kind != kind {
			continue
		}
		a, err := vsd.Parse(h.ID)
		if err != nil || a.Kind != vsd.KindShape || a.InMaster || a.Shape != o.source || containerOf(a) != o.page {
			continue
		}
		return h.ID
	}
	return ""
}
