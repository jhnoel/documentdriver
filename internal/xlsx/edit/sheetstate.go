package edit

import (
	"fmt"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// sheetEntry returns the workbook's index-th <sheet> element (tab
// order) through the workbook handle.
func (w *Workspace) sheetEntry(index int) (*tree.Node, error) {
	h, err := w.WorkbookHandle()
	if err != nil {
		return nil, err
	}
	sheets := sml.MainChild(h.Elem(0), "sheets")
	if sheets == nil {
		return nil, fmt.Errorf("edit: the workbook has no sheets element")
	}
	i := 0
	for e := range sheets.ElementsSeq() {
		if !e.Is(sheets.Space(), "sheet") { // as sml.SheetEntries counts
			continue
		}
		if i == index {
			return e, nil
		}
		i++
	}
	return nil, fmt.Errorf("edit: sheet entry %d is gone", index)
}

// SetSheetState sets the index-th sheet's sheet@state to state as
// stored ("hidden", "veryHidden"), or removes the attribute for
// "visible" (its default, as Excel writes a visible sheet), then
// ReloadBook. A sheet already in that state is left alone. The caller
// keeps one sheet visible.
func (w *Workspace) SetSheetState(index int, state string) error {
	e, err := w.sheetEntry(index)
	if err != nil {
		return err
	}
	cur, has := e.Attr("state")
	if !has {
		cur = "visible"
	}
	if cur == state {
		return nil
	}
	h, err := w.WorkbookHandle()
	if err != nil {
		return err
	}
	if state == "visible" {
		err = h.RemoveNodeAttr(e, "state")
	} else {
		err = h.SetNodeAttr(e, "state", state)
	}
	if err != nil {
		return err
	}
	return w.ReloadBook()
}

// ActiveTabs returns each bookViews/workbookView's activeTab, in
// document order (0, the schema default, when absent or not an index);
// a workbook with no bookViews has one view, on sheet 0.
func (w *Workspace) ActiveTabs() ([]int, error) {
	h, err := w.WorkbookHandle()
	if err != nil {
		return nil, err
	}
	views := sml.MainChild(h.Elem(0), "bookViews")
	if views == nil {
		return []int{0}, nil
	}
	var out []int
	for e := range views.ElementsSeq() {
		if !e.Is(views.Space(), "workbookView") {
			continue
		}
		tab := 0
		if v, ok := e.Attr("activeTab"); ok {
			if n, ok := sml.ParseIndex(v); ok {
				tab = n
			}
		}
		out = append(out, tab)
	}
	return out, nil
}

// SetActiveTab sets the view-th workbookView's activeTab to tab, or
// removes the attribute for 0, its default, as Excel writes it. A
// workbook with no bookViews gets <bookViews><workbookView/> for a tab
// other than 0 (ensureBookView).
func (w *Workspace) SetActiveTab(view, tab int) error {
	h, err := w.WorkbookHandle()
	if err != nil {
		return err
	}
	views := sml.MainChild(h.Elem(0), "bookViews")
	if views == nil {
		if tab == 0 {
			return nil
		}
		if views, err = w.ensureBookView(); err != nil {
			return err
		}
	}
	i := 0
	for e := range views.ElementsSeq() {
		if !e.Is(views.Space(), "workbookView") {
			continue
		}
		if i == view {
			if tab == 0 {
				// 0 is the default, which Excel leaves unwritten.
				return h.RemoveNodeAttr(e, "activeTab")
			}
			return h.SetNodeAttr(e, "activeTab", strconv.Itoa(tab))
		}
		i++
	}
	return fmt.Errorf("edit: workbookView %d is gone", view)
}

// ensureBookView returns the workbook's bookViews, first adding
// <bookViews><workbookView/></bookViews> where the schema puts it when
// there is none (every workbookView attribute is optional).
func (w *Workspace) ensureBookView() (*tree.Node, error) {
	h, err := w.WorkbookHandle()
	if err != nil {
		return nil, err
	}
	root := h.Elem(0)
	if v := sml.MainChild(root, "bookViews"); v != nil {
		return v, nil
	}
	var wr splice.Writer
	wr.Start("bookViews")
	wr.Start("workbookView")
	wr.End()
	wr.End()
	frag, err := wr.String()
	if err != nil {
		return nil, err
	}
	if err := w.insertSmall(w.wb, root, "x:CT_Workbook", "bookViews", frag); err != nil {
		return nil, err
	}
	return sml.MainChild(root, "bookViews"), nil
}
