package edit

import (
	"fmt"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// MoveSheet moves the from-th sheet entry (tab order) to just before
// (after false) or after (after true) the to-th, then ReloadBook. What
// names a sheet by tab index follows it: every definedName@localSheetId
// and each workbookView's activeTab (0 when absent, so moving the first
// sheet writes it, and a move to 0 removes it, as Excel writes 0); a value that names no sheet is left as it is.
// workbookView@firstSheet is where the tab bar is scrolled, not a
// sheet, and stays. It returns the new position of every old
// index. Moving a sheet next to itself, or to where it already is,
// changes nothing.
func (w *Workspace) MoveSheet(from, to int, after bool) ([]int, error) {
	n := len(w.sheets)
	if from < 0 || from >= n || to < 0 || to >= n {
		return nil, fmt.Errorf("edit: sheet move %d to %d outside %d sheets", from, to, n)
	}
	order := make([]int, 0, n) // old indices in their new order
	for i := range n {
		if i == from {
			continue
		}
		if i == to && !after {
			order = append(order, from)
		}
		order = append(order, i)
		if i == to && after {
			order = append(order, from)
		}
	}
	if from == to {
		order = order[:0]
		for i := range n {
			order = append(order, i)
		}
	}
	perm := make([]int, n)
	moved := false
	for pos, old := range order {
		perm[old] = pos
		moved = moved || pos != old
	}
	if !moved {
		return perm, nil
	}
	h, err := w.WorkbookHandle()
	if err != nil {
		return nil, err
	}
	root := h.Elem(0)
	sheets := sml.MainChild(root, "sheets")
	if sheets == nil {
		return nil, fmt.Errorf("edit: the workbook has no sheets element")
	}
	var entries []*tree.Node
	for e := range sheets.ElementsSeq() {
		if e.Is(sheets.Space(), "sheet") { // as sml.SheetEntries counts
			entries = append(entries, e)
		}
	}
	if len(entries) != n {
		return nil, fmt.Errorf("edit: %d sheet entries for %d sheets", len(entries), n)
	}
	if after {
		err = h.PutAfter(entries[from], entries[to])
	} else {
		err = h.PutBefore(entries[from], entries[to])
	}
	if err != nil {
		return nil, err
	}
	remap := func(e *tree.Node, attr, absent string) error {
		v, ok := e.Attr(attr)
		if !ok {
			if absent == "" {
				return nil
			}
			v = absent
		}
		i, ok := sml.ParseIndex(v)
		if !ok || i < 0 || i >= n || perm[i] == i {
			return nil
		}
		if perm[i] == 0 && absent == "0" {
			// 0 is the default, which Excel leaves unwritten.
			return h.RemoveNodeAttr(e, attr)
		}
		return h.SetNodeAttr(e, attr, strconv.Itoa(perm[i]))
	}
	if names := sml.MainChild(root, "definedNames"); names != nil {
		for e := range names.ElementsSeq() {
			if !e.Is(names.Space(), "definedName") {
				continue
			}
			if err := remap(e, "localSheetId", ""); err != nil {
				return nil, err
			}
		}
	}
	views := sml.MainChild(root, "bookViews")
	if views == nil && perm[0] != 0 {
		// No bookViews is one view on sheet 0, which moved.
		if views, err = w.ensureBookView(); err != nil {
			return nil, err
		}
	}
	if views != nil {
		for e := range views.ElementsSeq() {
			if !e.Is(views.Space(), "workbookView") {
				continue
			}
			if err := remap(e, "activeTab", "0"); err != nil {
				return nil, err
			}
		}
	}
	return perm, w.ReloadBook()
}
