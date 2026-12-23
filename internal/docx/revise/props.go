package revise

import (
	"slices"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// propChanges are the property-change records and the snapshot each keeps
// of the properties before the change (numberingChange keeps none).
var propChanges = map[string]string{
	"rPrChange": "rPr", "pPrChange": "pPr", "sectPrChange": "sectPr", "tblPrChange": "tblPr",
	"trPrChange": "trPr", "tcPrChange": "tcPr", "tblGridChange": "tblGrid", "numberingChange": "",
}

// isRecord reports whether n is a property-change record, by local name
// in any namespace, as docxdriver matches revision kinds.
func isRecord(n *tree.Node) bool {
	if !model.IsElement(n) {
		return false
	}
	_, ok := propChanges[n.Local()]
	return ok
}

// settledSnapshot returns the snapshot property-change record n keeps ("" for
// none) and whether n is a record Settle resolves: every isRecord, and a
// w:tblPrExChange, which the listing gives among the table changes (structureRevisions).
func settledSnapshot(n *tree.Node) (string, bool) {
	if model.IsW(n, "tblPrExChange") {
		return "tblPrEx", true
	}
	return propChanges[n.Local()], isRecord(n)
}

// nextRecord returns the first record (settledSnapshot) at or after from in document order,
// within scope, that ok accepts.
func nextRecord(from, scope *tree.Node, ok func(*tree.Node) bool) *tree.Node {
	var found *tree.Node
	visit := func(n *tree.Node) bool {
		if found != nil {
			return false
		}
		if _, record := settledSnapshot(n); n != scope && record && ok(n) {
			found = n
			return false
		}
		return true
	}
	from.Walk(visit)
	for n := from; found == nil && n != scope && n.Parent() != nil; n = n.Parent() {
		for s := n.NextSibling(); s != nil; s = s.NextSibling() {
			if found != nil {
				break
			}
			s.Walk(visit)
		}
	}
	return found
}

// properties settles the selected property-change records one at a time,
// first first: accept drops the record, reject restores its snapshot into
// the live container. Resolving a record changes only its container, so
// the scan resumes at the container's parent; rejecting can bring a
// record out of a snapshot (an rPrChange in a pPrChange's snapshot), which
// the scan then meets.
func (s *settler) properties(scope *tree.Node) error {
	from := scope
	for {
		r := nextRecord(from, scope, s.picked)
		if r == nil {
			return nil
		}
		from = scope
		if p := r.Parent(); p != nil && p.Parent() != nil {
			from = p.Parent()
		}
		if err := s.resolveProperty(r); err != nil {
			return err
		}
		s.count++
	}
}

// markersOf are the revisions a property container holds beside its
// properties, by the container's name: those of a paragraph mark, a table
// row and a cell.
var markersOf = map[string][]string{
	"rPr":  {"ins", "del", "moveFrom", "moveTo"},
	"trPr": {"ins", "del"},
	"tcPr": {"cellIns", "cellDel", "cellMerge"},
}

// resolveProperty settles one property-change record (revisions.rs
// resolve_property_change).
func (s *settler) resolveProperty(r *tree.Node) error {
	inner, _ := settledSnapshot(r)
	parent := r.Parent()
	if s.dropRecordProps && inner == "rPr" && isMarkRPr(parent) {
		// Settling the record can leave the mark's properties empty: a
		// tracked change created them to hold it, or the change emptied
		// what the input held. emptiedMarkProps drops them then, as it
		// does for a settled mark revision.
		s.markProps = append(s.markProps, parent)
	}
	if s.dropRecordProps && inner == "pPr" && model.IsW(parent, "pPr") && model.IsW(parent.Parent(), "p") {
		// Settling a w:pPrChange can leave the paragraph's properties
		// empty (an accepted change that removed its only property):
		// emptiedMarkProps drops them then. An empty w:pPr the input
		// stored held no record and is kept (R4).
		s.paraProps = append(s.paraProps, parent)
	}
	if s.accept || inner == "" || parent == nil {
		return s.remove(r)
	}
	snapshot := model.ChildW(r, inner)
	var old []*tree.Node
	switch {
	case snapshot != nil:
		old = slices.Clone(snapshot.Children())
	case inner != "pPr" && inner != "rPr":
		// A table grid, section or table record with no snapshot only
		// goes: restoring an empty one would break its container.
		return s.remove(r)
	}
	// An empty paragraph or run record (no snapshot) records properties
	// that were empty before the change (LibreOffice writes one for a
	// paragraph that had only its default style, UnknownStyleInRedline
	// .docx): rejecting it restores none.
	// A paragraph mark's rPr snapshot can hold the mark's own revision
	// (w:del, w:ins, w:moveFrom, w:moveTo): restoring it would bring back a
	// revision this settle already resolved, so reject-all would leave one.
	// docxdriver restores it (n830205.docx keeps a w:del); it is dropped.
	// The mark's current revision, when this settle leaves it pending
	// (another author's, under a narrowed selection), stays in place: it
	// is CT_ParaRPr's first child, before the restored properties. A row's
	// and a cell's marker this settle leaves pending stays the same way, after the restored properties,
	// and so does a cell's w:cellMerge until merges settles it.
	marker := func(c *tree.Node) bool {
		return slices.ContainsFunc(markersOf[inner], func(l string) bool { return model.IsW(c, l) })
	}
	old = slices.DeleteFunc(old, marker)
	current := slices.Clone(parent.Children())
	if inner == "rPr" {
		current = slices.DeleteFunc(current, marker)
	}
	var retained []*tree.Node
	for _, c := range current {
		if marker(c) && (!s.picked(c) || model.IsW(c, "cellMerge")) || inner == "pPr" && (model.IsW(c, "rPr") || model.IsW(c, "sectPr")) ||
			inner == "sectPr" && (model.IsW(c, "headerReference") || model.IsW(c, "footerReference")) {
			retained = append(retained, c)
		}
	}
	// Imported documents can put sectPr before rPr: the CT_PPr tail goes
	// back in schema order.
	slices.SortStableFunc(retained, func(a, b *tree.Node) int {
		return boolInt(model.IsW(a, "sectPr")) - boolInt(model.IsW(b, "sectPr"))
	})
	if inner == "pPr" {
		// A snapshot that holds the mark's properties or a section break,
		// which are no part of it, gives way to the paragraph's own.
		old = slices.DeleteFunc(old, func(c *tree.Node) bool {
			return slices.ContainsFunc(retained, func(k *tree.Node) bool { return model.IsW(c, k.Local()) })
		})
	}
	appendAll := func(nodes []*tree.Node) error {
		for _, c := range nodes {
			if c.Kind() != tree.ElementNode {
				continue
			}
			if err := s.h.Append(parent, c); err != nil {
				return wrap(err)
			}
		}
		return nil
	}
	if inner == "sectPr" {
		if err := appendAll(retained); err != nil {
			return err
		}
	}
	if err := appendAll(old); err != nil {
		return err
	}
	for _, c := range current {
		if !slices.Contains(retained, c) {
			if err := s.remove(c); err != nil {
				return err
			}
		}
	}
	if inner != "sectPr" {
		if err := appendAll(retained); err != nil {
			return err
		}
	}
	// A row (its table property exceptions included), cell or paragraph that had no properties before the change
	// gets none back, rather than an empty optional container (a tracked
	// change creates the container to hold its record; R2). The container
	// held the record, so it is never one the input stored empty (R4).
	paragraph := inner == "pPr" && parent.Parent() != nil && model.IsW(parent.Parent(), "p")
	if (inner == "trPr" || inner == "tblPrEx" || inner == "tcPr" || paragraph) && len(parent.Children()) == 0 && len(parent.Attrs()) == 0 {
		return s.remove(parent)
	}
	return nil
}

// numbering settles the selected w:ins marks of w:numPr elements, which
// record that the paragraph was numbered: accept drops the mark, reject the
// w:numPr, and the w:pPr with it when it held nothing else.
func (s *settler) numbering(scope *tree.Node) error {
	marked := func(n *tree.Node) bool {
		return model.IsW(n, "ins") && n.Parent() != nil && model.IsW(n.Parent(), "numPr") && s.picked(n)
	}
	return each(scope, marked, func(m *tree.Node) error {
		s.count++
		if s.accept {
			return s.remove(m)
		}
		num := m.Parent()
		ppr := num.Parent()
		if err := s.remove(num); err != nil {
			return err
		}
		if model.IsW(ppr, "pPr") && ppr.Parent() != nil && model.IsW(ppr.Parent(), "p") && len(ppr.Children()) == 0 && len(ppr.Attrs()) == 0 {
			return s.remove(ppr)
		}
		return nil
	})
}

// isMarkRPr reports whether n is a paragraph mark's w:rPr: the w:rPr of
// a story paragraph's own w:pPr (not one inside a pPrChange snapshot).
func isMarkRPr(n *tree.Node) bool {
	if n == nil || !model.IsW(n, "rPr") {
		return false
	}
	ppr := n.Parent()
	return ppr != nil && model.IsW(ppr, "pPr") && ppr.Parent() != nil && model.IsW(ppr.Parent(), "p")
}

// boolInt returns 1 for true and 0 for false.
func boolInt(b bool) int {
	if b {
		return 1
	}
	return 0
}

// recordAttrs are the attributes of a new property-change record named
// record under bag: w:id, then w:author and w:date where the record's
// schema type has them (w:tblGridChange is CT_Markup: an id alone).
func recordAttrs(bag *tree.Node, record, author, date string) [][2]string {
	out := [][2]string{{"w:id", "0"}}
	typ := ""
	if bt, ok := docxedit.Type(bag); ok {
		typ, _ = schema.ChildType(bt, "w:"+record)
	}
	for _, a := range [][2]string{{"author", author}, {"date", date}} {
		if _, ok := schema.AttrType(typ, a[0]); ok || typ == "" {
			out = append(out, [2]string{"w:" + a[0], a[1]})
		}
	}
	return out
}
