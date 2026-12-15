package edit

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// References to cellXfs entries (ruling C18, generalising C13). A
// plan's new cellXfs entry must not land on an index that a cell, row
// or column style of the workbook names: that cell would take the
// plan's format. The guard judges the workbook as the plan has left it
// at the op, as the dxfs guard does (dxfNamedAt): a style the plan
// removed (its sheet or row deleted) no longer blocks, and a copy's
// style blocks like its source's. The input's integrity check (a scan
// of every cell against the list, which the caller runs at most once a
// plan, at the first append) says which indices can be named at all: a
// plan writes a style past the list only by copying one the input
// has. So no second pass over sheetData runs unless an append lands on
// an index the input names (or may name: more than the check keeps);
// then the worksheets are scanned as the plan has left them
// (xfScanFrom), and that result is kept until another append hits it.

// Dangling is what the input's worksheets name past the cellXfs list,
// as the integrity check found it.
type Dangling struct {
	// XF holds each cellXfs index past the list that a cell, row or
	// column style names.
	XF map[int]bool
	// XFMore is set when a worksheet names more distinct such indices
	// than the check keeps by value: every index past the list may be
	// named.
	XFMore bool
}

// SetDangling sets the source of the input's dangling indices: fn is
// called at most once, at the plan's first cellXfs append. Without one
// (a workspace no plan runs on) no append is refused for it.
func (w *Workspace) SetDangling(fn func() Dangling) { w.danglingFn = fn }

// xfNamedAt returns *Unreadable when a cell, row or column style of the
// workbook as the plan has left it names cellXfs index id, the index
// apply is about to append at. The first call records the input's
// dangling indices (danglingFn) and the list's length then (the
// input's); an id they do not name passes, and one they name (or may)
// is judged by a scan of the worksheets as they are now, whose result
// replaces the record.
func (st *Styles) xfNamedAt(id int) error {
	w := st.w
	if w.danglingFn == nil {
		return nil
	}
	if w.dangling == nil {
		d := w.danglingFn()
		w.dangling, w.xfsIn = &d, id
	}
	if !w.dangling.XF[id] && !w.dangling.XFMore {
		return nil
	}
	now, err := w.xfScanFrom(w.xfsIn)
	if err != nil {
		return err
	}
	w.dangling = &Dangling{XF: map[int]bool{}}
	for i := range now {
		w.dangling.XF[i] = true
	}
	where, named := now[id]
	if !named {
		return nil
	}
	target := st.part
	if target == "" {
		target = w.wb
	}
	return &Unreadable{Target: target, Detail: "a cell, row or column style of the input names cellXfs entry " + strconv.Itoa(id) +
		", which does not exist (" + where + " with " + strconv.Itoa(w.xfsIn) + " cell formats); the tool does not add a cell format there"}
}

// xfScanFrom returns the cellXfs indices of at least from that a cell,
// row or column style of a worksheet names, as the plan has left the
// worksheets (an open sheet's current text, Sheet.Text; any other's
// through partText), each with the first place naming it in tab order
// ("style 5 at Budget!A1"). A worksheet that cannot be read or is not
// well formed is skipped: nothing reads a style from it.
func (w *Workspace) xfScanFrom(from int) (map[int]string, error) {
	named := map[int]string{}
	for _, ref := range w.sheets {
		if ref.Part == "" || ref.Kind != KindWorksheet {
			continue
		}
		v := &xfScan{sheet: ref.Name, from: from, named: map[int]string{}}
		if s, open := w.open[opc.PartKey(ref.Part)]; open {
			text, err := s.Text()
			if err != nil {
				return nil, err
			}
			v.scan(text)
		} else if _, err := w.partText(ref.Part, v.scan); err != nil {
			return nil, err
		}
		for id, where := range v.named {
			if _, seen := named[id]; !seen {
				named[id] = where
			}
		}
	}
	return named, nil
}

// xfScan is the tree.Scan visitor of xfScanFrom over one worksheet: it
// records each cellXfs index of at least from that a c or row s, or a
// col style, of the SpreadsheetML main namespace names, with the first
// place naming it, in the integrity check's words.
type xfScan struct {
	ns    tree.NSStack
	sheet string
	from  int
	row   int
	named map[int]string
}

// scan scans src, keeping what it found only when src is well formed.
func (v *xfScan) scan(src string) {
	if err := tree.ScanString(src, v); err != nil {
		clear(v.named)
	}
}

// Start records the style an element names.
func (v *xfScan) Start(n *tree.Node) error {
	v.ns.Push(n)
	if !sml.IsMain(v.ns.Space(n)) {
		return nil
	}
	attr, where := "s", ""
	switch n.Local() {
	case "row":
		v.row++
		if r, ok := n.Attr("r"); ok {
			if i, ok := sml.ParseIndex(r); ok {
				v.row = i
			}
		}
		where = "row " + strconv.Itoa(v.row)
	case "c":
		where = "row " + strconv.Itoa(v.row)
		if r, ok := n.Attr("r"); ok {
			where = r
		}
	case "col":
		attr = "style"
		lo, _ := n.Attr("min")
		where = "column " + lo
	default:
		return nil
	}
	val, ok := n.Attr(attr)
	if !ok {
		return nil
	}
	if i, ok := sml.ParseIndex(val); ok && i >= v.from {
		if _, seen := v.named[i]; !seen {
			v.named[i] = "style " + val + " at " + v.sheet + "!" + where
		}
	}
	return nil
}

// End pops the element's namespace declarations.
func (v *xfScan) End(*tree.Node) error {
	v.ns.Pop()
	return nil
}

// Leaf ignores text and other leaves.
func (v *xfScan) Leaf(*tree.Node) error { return nil }
