package edit

import "strconv"

// References to cellXfs entries (ruling C18, generalising C13). A
// plan's new cellXfs entry must not land on an index that a cell, row
// or column style of the workbook already names: that cell would take
// the plan's format. The indices come from the input's integrity check
// (a scan of every cell against the list, which the caller runs, at
// most once a plan, when the first entry is appended), not from a second
// pass over sheetData here. A copy a plan makes holds only its source's
// styles, which the input check has read, so the input's indices cover
// the copies too. A reference the plan overwrote still counts: the
// check is of the input.

// Dangling is what the input's worksheets name past the cellXfs list,
// as the integrity check found it.
type Dangling struct {
	// XF maps each cellXfs index past the list that a cell, row or
	// column style names to where the check found it, in its words
	// ("style 5 at Budget!A1 with 1 cell formats"; "" when the check
	// kept no instance of it).
	XF map[int]string
	// XFMore is set when a worksheet names more distinct such indices
	// than the check keeps by value: every index past the list may be
	// named. It says where ("" for nowhere).
	XFMore string
}

// SetDangling sets the source of the input's dangling indices: fn is
// called at most once, at the plan's first cellXfs append. Without one
// (a workspace no plan runs on) no append is refused for it.
func (w *Workspace) SetDangling(fn func() Dangling) { w.danglingFn = fn }

// xfNamedAt returns *Unreadable when a style of the input names cellXfs
// index id, the index apply is about to append at.
func (st *Styles) xfNamedAt(id int) error {
	w := st.w
	if w.danglingFn == nil {
		return nil
	}
	if w.dangling == nil {
		d := w.danglingFn()
		w.dangling = &d
	}
	where, named := w.dangling.XF[id]
	if !named && w.dangling.XFMore == "" {
		return nil
	}
	if !named {
		where = w.dangling.XFMore
	}
	detail := "a cell, row or column style of the input names cellXfs entry " + strconv.Itoa(id) + ", which does not exist"
	if !named {
		detail = "the input names more cellXfs entries that do not exist than the tool keeps count of, so entry " + strconv.Itoa(id) + " may be one of them"
	}
	if where != "" {
		detail += " (" + where + ")"
	}
	target := st.part
	if target == "" {
		target = w.wb
	}
	return &Unreadable{Target: target, Detail: detail + "; the tool does not add a cell format there"}
}
