package edit

import (
	"cmp"
	"errors"
	"fmt"
	"slices"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// SheetDeletion is what DeleteSheet removed.
type SheetDeletion struct {
	// Names are the sheet-scoped defined names (definedName@name as
	// stored) removed with the sheet, in document order.
	Names []string
	// Parts are the deleted parts: the sheet's part and the parts only it
	// reached (OwnedParts).
	Parts []string
}

// OwnedParts returns the index-th sheet's part and every part reachable
// from it through internal relationships that no other part reaches
// from the package's relationships, sorted by part key: its drawings and
// their charts and images, comments, VML, tables, pivot tables, printer
// settings. A part the rest of the package also reaches (a pivot cache,
// an image shared with another sheet) is not owned. When the walk cannot
// read some relationships part, or another sheet entry shares the
// sheet's part, it returns only what it can prove: the sheet's part
// alone, or nothing. A sheet whose part is missing owns nothing.
func (w *Workspace) OwnedParts(index int) ([]string, error) {
	if index < 0 || index >= len(w.sheets) {
		return nil, fmt.Errorf("edit: sheet %d outside %d sheets", index, len(w.sheets))
	}
	ref := w.sheets[index]
	if ref.Part == "" || !w.pkg.Has(ref.Part) {
		return nil, nil
	}
	key := opc.PartKey(ref.Part)
	for _, other := range w.sheets {
		if other.Index != index && other.Part != "" && opc.PartKey(other.Part) == key {
			return nil, nil
		}
	}
	alive, ok := w.reach("/", key, nil)
	if !ok {
		return []string{ref.Part}, nil
	}
	mine, _ := w.reach(ref.Part, "", nil)
	var out []string
	for k, name := range mine {
		if _, live := alive[k]; !live {
			out = append(out, name)
		}
	}
	slices.SortFunc(out, func(a, b string) int { return cmp.Compare(opc.PartKey(a), opc.PartKey(b)) })
	return out, nil
}

// RelTargets returns the parts the package reaches through a
// relationship of one of types (ctypes.Is, so Strict types match), by
// key, from one walk of every relationships part reachable from the
// package's: charts by RelChart, pivot caches by
// RelPivotCacheDefinition. It is linear in the relationships, where a
// content-type lookup per part is not. ok is false when some
// relationships part did not parse.
func (w *Workspace) RelTargets(types ...string) (map[string]string, bool) {
	out := map[string]string{}
	_, ok := w.reach("/", "", func(r opc.Relationship, target string) {
		for _, t := range types {
			if ctypes.Is(r.Type, t) {
				out[opc.PartKey(target)] = target
			}
		}
	})
	return out, ok
}

// reach walks internal relationships from source (a part, or "/" for
// the package) and returns the parts it reaches, by key: source itself
// when it is a part, never the part keyed skip, and only parts the
// package has. visit, when set, sees every internal relationship to a
// part the package has, once per relationship. ok is false when some
// relationships part did not parse (what it names is unknown).
func (w *Workspace) reach(source, skip string, visit func(r opc.Relationship, target string)) (map[string]string, bool) {
	seen := map[string]string{}
	queue := []string{source}
	if source != "/" {
		seen[opc.PartKey(source)] = source
	}
	ok := true
	for len(queue) > 0 {
		src := queue[0]
		queue = queue[1:]
		rels, err := w.pkg.Rels(src)
		if err != nil {
			ok = false
			continue
		}
		for _, r := range rels.All() {
			if r.External() {
				continue
			}
			target, err := rels.TargetPart(r)
			if err != nil || !w.pkg.Has(target) {
				continue
			}
			if visit != nil {
				visit(r, target)
			}
			k := opc.PartKey(target)
			if _, done := seen[k]; done || k == skip {
				continue
			}
			seen[k] = target
			queue = append(queue, target)
		}
	}
	return seen, ok
}

// DeleteSheet deletes the index-th sheet (tab order): its <sheet> entry,
// its workbook relationship, its part and the parts it owns
// (OwnedParts, each with its relationships part), then ReloadBook. What
// names a sheet by tab index follows: the sheet's own defined names
// (definedName@localSheetId equal to index) go, with definedNames when
// none is left, and a higher localSheetId drops by one; each
// workbookView's activeTab after the sheet drops by one, and one on the
// sheet moves to the sheet that takes its place (the one before when it
// was last), and firstSheet stays on a sheet. 0 is written by removing
// the attribute, as Excel writes it. The caller keeps a sheet visible,
// fixes the active tab's visibility and rewrites the references.
func (w *Workspace) DeleteSheet(index int) (SheetDeletion, error) {
	n := len(w.sheets)
	if n < 2 {
		return SheetDeletion{}, errors.New("edit: a workbook keeps one sheet")
	}
	owned, err := w.OwnedParts(index)
	if err != nil {
		return SheetDeletion{}, err
	}
	w.partRefs = nil
	ref := w.sheets[index]
	entry, err := w.sheetEntry(index)
	if err != nil {
		return SheetDeletion{}, err
	}
	h, err := w.WorkbookHandle()
	if err != nil {
		return SheetDeletion{}, err
	}
	for i := range w.refsIn {
		if w.refsIn[i].ID == ref.ID {
			w.refsIn[i].ID = -1
		}
	}
	root := h.Elem(0)
	var del SheetDeletion
	if names := sml.MainChild(root, "definedNames"); names != nil {
		var gone []*tree.Node
		for e := range names.ElementsSeq() {
			if !e.Is(names.Space(), "definedName") {
				continue
			}
			v, has := e.Attr("localSheetId")
			i, ok := sml.ParseIndex(v)
			switch {
			case !has || !ok:
			case i == index:
				gone = append(gone, e)
				name, _ := e.Attr("name")
				del.Names = append(del.Names, name)
			case i > index:
				if err := h.SetNodeAttr(e, "localSheetId", strconv.Itoa(i-1)); err != nil {
					return SheetDeletion{}, err
				}
			}
		}
		for _, e := range gone {
			if err := h.RemoveNode(e); err != nil {
				return SheetDeletion{}, err
			}
		}
		if len(gone) > 0 && !names.HasElements() {
			if err := h.RemoveNode(names); err != nil {
				return SheetDeletion{}, err
			}
		}
	}
	if views := sml.MainChild(root, "bookViews"); views != nil {
		for e := range views.ElementsSeq() {
			if !e.Is(views.Space(), "workbookView") {
				continue
			}
			for _, attr := range []string{"activeTab", "firstSheet"} {
				if err := shiftTab(h, e, attr, index, n); err != nil {
					return SheetDeletion{}, err
				}
			}
		}
	}
	if err := h.RemoveNode(entry); err != nil {
		return SheetDeletion{}, err
	}
	if ref.RID != "" {
		rels, err := w.pkg.Rels(w.wb)
		if err != nil {
			return SheetDeletion{}, err
		}
		w.core.DeclarePart(rels.Name())
		rels.Remove(ref.RID)
	}
	if ref.Part != "" {
		delete(w.open, opc.PartKey(ref.Part))
	}
	for _, part := range owned {
		if rp := opc.RelsName(part); w.pkg.Has(rp) {
			if err := w.DeletePart(rp); err != nil {
				return SheetDeletion{}, err
			}
		}
		if err := w.DeletePart(part); err != nil {
			return SheetDeletion{}, err
		}
		del.Parts = append(del.Parts, part)
	}
	return del, w.ReloadBook()
}

// shiftTab moves a workbookView tab index attribute (activeTab,
// firstSheet; absent is 0) for deleting sheet index of n: an index after
// it drops by one, and any index stays below n-1. 0 removes the
// attribute. A value that is not an index is left as it is.
func shiftTab(h *core.Handle, e *tree.Node, attr string, index, n int) error {
	v, has := e.Attr(attr)
	cur := 0
	if has {
		i, ok := sml.ParseIndex(v)
		if !ok {
			return nil
		}
		cur = i
	}
	next := cur
	if cur > index {
		next = cur - 1
	}
	next = min(next, n-2)
	if next == cur && (has || next != 0) {
		return nil
	}
	if next == 0 {
		if !has {
			return nil
		}
		return h.RemoveNodeAttr(e, attr)
	}
	return h.SetNodeAttr(e, attr, strconv.Itoa(next))
}
