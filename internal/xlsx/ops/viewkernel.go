package ops

import (
	"slices"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// The sheet view kernel (sheet.set): pure, over a worksheet's
// sheetViews element as text.

// ViewsHead reads views (a sheetViews element as written, "" for none)
// as sheet.ReadHead reads a worksheet's: the first sheetView's
// topLeftCell and the first pane in it. Names match by local name.
func ViewsHead(views string) (sheet.HeadInfo, error) {
	hs, err := ViewsHeads(views)
	if err != nil || len(hs) == 0 {
		return sheet.HeadInfo{}, err
	}
	return hs[0], nil
}

// ViewsHeads is ViewsHead for every sheetView of views, in order.
func ViewsHeads(views string) ([]sheet.HeadInfo, error) {
	if views == "" {
		return nil, nil
	}
	root, err := xmlscan.Next(views, 0)
	if err != nil || root.Kind != xmlscan.StartTag {
		return nil, err
	}
	contentEnd, _, err := xmlscan.ElementEnd(views, root)
	if err != nil {
		return nil, err
	}
	var out []sheet.HeadInfo
	for i := root.End; i < contentEnd; {
		t, err := xmlscan.Next(views, i)
		if err != nil {
			return nil, err
		}
		i = t.End
		if !t.IsElement() {
			continue
		}
		_, end, err := xmlscan.ElementEnd(views, t)
		if err != nil {
			return nil, err
		}
		if t.Local(views) == "sheetView" {
			h, err := viewHead(views, t)
			if err != nil {
				return nil, err
			}
			out = append(out, h)
		}
		i = end
	}
	return out, nil
}

// viewHead reads the sheetView tag t of src: its topLeftCell and its
// first pane.
func viewHead(src string, t xmlscan.Token) (sheet.HeadInfo, error) {
	h := sheet.HeadInfo{View: true, ViewTopLeft: attrOf(src, t, "topLeftCell")}
	end, _, err := xmlscan.ElementEnd(src, t)
	if err != nil {
		return h, err
	}
	for j := t.End; j < end; {
		c, err := xmlscan.Next(src, j)
		if err != nil {
			return h, err
		}
		j = c.End
		if !c.IsElement() {
			continue
		}
		if c.Local(src) == "pane" {
			h.Pane = true
			h.XSplit, h.YSplit, h.PaneState = attrOf(src, c, "xSplit"), attrOf(src, c, "ySplit"), attrOf(src, c, "state")
			return h, nil
		}
		if _, j, err = xmlscan.ElementEnd(src, c); err != nil {
			return h, err
		}
	}
	return h, nil
}

// FrozenAt reports whether every view of views already has the freeze
// cell would write: frozen there, or for A1 not frozen. A view whose
// frozen pane does not parse counts as not frozen (read shows no freeze
// for it), so writing back A1 leaves it as it is.
func FrozenAt(views string, cell formula.Cell) (bool, error) {
	hs, err := ViewsHeads(views)
	if err != nil {
		return false, err
	}
	unfreeze := cell.Row == 1 && cell.Col == 1
	for _, h := range hs {
		got, frozen, ok := sheet.Freeze(h)
		switch {
		case !ok || !frozen:
			if !unfreeze {
				return false, nil
			}
		case unfreeze || got.Row != cell.Row || got.Col != cell.Col:
			return false, nil
		}
	}
	return len(hs) > 0 || unfreeze, nil
}

// attrOf is tag t's attribute name, decoded ("" when absent).
func attrOf(src string, t xmlscan.Token, name string) string {
	if a, ok := xmlscan.FindAttr(src, t, name); ok {
		return a.Value(src)
	}
	return ""
}

// FreezeViews returns views (a worksheet's sheetViews element as
// written, "" when it has none) with every sheetView frozen at cell:
// the rows above it and the columns left of it stay in view. A cell of
// A1 unfreezes. prefix is the worksheet's main prefix ("" or "x:").
//
// Freezing gives each sheetView one pane, written as Excel writes a
// frozen pane: xSplit (columns, when any), ySplit (rows, when any),
// topLeftCell the cell, activePane (bottomRight, topRight or
// bottomLeft) and state frozen; it drops sheetView@topLeftCell, so
// the frozen region starts at A1. Unfreezing removes the pane and
// keeps topLeftCell. Either way a selection naming a pane the view no
// longer has is dropped; selections in the panes that remain, and
// every other child and attribute, are kept as written. A worksheet
// with no sheetViews gets one sheetView (workbookViewId 0) when frozen
// and stays without when unfrozen.
func FreezeViews(views, prefix string, cell formula.Cell) (string, error) {
	fz := newFreeze(prefix, cell)
	pane, err := fz.pane()
	if err != nil {
		return "", err
	}
	if views == "" {
		if pane == "" {
			return "", nil
		}
		var w splice.Writer
		w.Start(prefix + "sheetViews")
		w.Start(prefix + "sheetView")
		w.Attr("workbookViewId", "0")
		fz.write(&w)
		w.End()
		w.End()
		return w.String()
	}
	root, err := xmlscan.Next(views, 0)
	if err != nil {
		return "", err
	}
	if root.Kind != xmlscan.StartTag {
		return "", xmlscan.ErrSyntax
	}
	contentEnd, _, err := xmlscan.ElementEnd(views, root)
	if err != nil {
		return "", err
	}
	var edits []xmlscan.Edit
	for i := root.End; i < contentEnd; {
		t, err := xmlscan.Next(views, i)
		if err != nil {
			return "", err
		}
		end := t.End
		if t.IsElement() {
			if _, end, err = xmlscan.ElementEnd(views, t); err != nil {
				return "", err
			}
			if t.Local(views) == "sheetView" {
				e, err := freezeView(views, t, fz, pane)
				if err != nil {
					return "", err
				}
				if len(e) > 0 {
					elem, err := emptied(views, t, end, e)
					if err != nil {
						return "", err
					}
					edits = append(edits, xmlscan.Edit{Start: t.Start, End: end, Text: elem})
				}
			}
		}
		i = end
	}
	return xmlscan.Apply(views, edits)
}

// emptied applies edits (offsets of src) to the element of tag t
// (ending at end) and returns its text, written as an empty tag when
// the edits left it no content: unfreezing a view that freezing had
// opened gives back the bytes it had.
func emptied(src string, t xmlscan.Token, end int, edits []xmlscan.Edit) (string, error) {
	shifted := make([]xmlscan.Edit, len(edits))
	for i, e := range edits {
		shifted[i] = xmlscan.Edit{Start: e.Start - t.Start, End: e.End - t.Start, Text: e.Text}
	}
	out, err := xmlscan.Apply(src[t.Start:end], shifted)
	if err != nil {
		return "", err
	}
	tag, err := xmlscan.Next(out, 0)
	if err != nil {
		return "", err
	}
	if tag.Kind != xmlscan.StartTag || tag.End >= len(out) {
		return out, nil
	}
	if next, err := xmlscan.Next(out, tag.End); err == nil && next.Kind == xmlscan.EndTag && next.End == len(out) {
		open := out[:tag.End-1]
		for open != "" && xmlscan.IsSpace(open[len(open)-1]) {
			open = open[:len(open)-1]
		}
		return open + "/>", nil
	}
	return out, nil
}

// freeze is one FreezeViews request: the pane it writes and the panes
// a view then has.
type freeze struct {
	prefix string
	cell   formula.Cell
	// x and y are the frozen columns and rows; active the pane that
	// scrolls (bottomRight, topRight or bottomLeft; "" when nothing is
	// frozen); panes those the view has, topLeft included.
	x, y   int
	active string
	panes  []string
}

// newFreeze describes a freeze at cell in a worksheet with prefix.
func newFreeze(prefix string, cell formula.Cell) freeze {
	f := freeze{prefix: prefix, cell: formula.Cell{Row: cell.Row, Col: cell.Col}, x: cell.Col - 1, y: cell.Row - 1, panes: []string{"topLeft"}}
	switch {
	case f.x > 0 && f.y > 0:
		f.active = "bottomRight"
		f.panes = append(f.panes, "topRight", "bottomLeft", "bottomRight")
	case f.x > 0:
		f.active = "topRight"
		f.panes = append(f.panes, "topRight")
	case f.y > 0:
		f.active = "bottomLeft"
		f.panes = append(f.panes, "bottomLeft")
	}
	return f
}

// write writes the pane element to w (nothing when nothing is frozen):
// xSplit, ySplit, topLeftCell, activePane and state, in the order and
// form Excel writes a frozen pane.
func (f freeze) write(w *splice.Writer) {
	if f.active == "" {
		return
	}
	w.Start(f.prefix + "pane")
	if f.x > 0 {
		w.Attr("xSplit", strconv.Itoa(f.x))
	}
	if f.y > 0 {
		w.Attr("ySplit", strconv.Itoa(f.y))
	}
	w.Attr("topLeftCell", f.cell.String())
	w.Attr("activePane", f.active)
	w.Attr("state", "frozen")
	w.End()
}

// pane is the pane element as text ("" when nothing is frozen).
func (f freeze) pane() (string, error) {
	var w splice.Writer
	f.write(&w)
	return w.String()
}

// freezeView returns the edits that give the sheetView tag t of src
// the freeze fz (its pane element pane, "" for none), keeping only
// selections in fz's panes.
func freezeView(src string, t xmlscan.Token, fz freeze, pane string) ([]xmlscan.Edit, error) {
	var edits []xmlscan.Edit
	tag := src[t.Start:t.End]
	if pane != "" {
		var err error
		if tag, err = xmlscan.EditTag(src, t, xmlscan.AttrEdit{Name: "topLeftCell", Remove: true}); err != nil {
			return nil, err
		}
	}
	if t.Kind == xmlscan.EmptyTag {
		if pane == "" {
			if tag != src[t.Start:t.End] {
				edits = append(edits, xmlscan.Edit{Start: t.Start, End: t.End, Text: tag})
			}
			return edits, nil
		}
		// The empty tag opens to hold the pane: rewritten through the
		// Writer with its attributes (values as they decode).
		tt, err := xmlscan.Next(tag, 0)
		if err != nil {
			return nil, err
		}
		var w splice.Writer
		w.Start(tt.Name(tag))
		for a := range xmlscan.Attrs(tag, tt) {
			w.Attr(a.Name(tag), a.Value(tag))
		}
		fz.write(&w)
		w.End()
		out, err := w.String()
		if err != nil {
			return nil, err
		}
		return []xmlscan.Edit{{Start: t.Start, End: t.End, Text: out}}, nil
	}
	if tag != src[t.Start:t.End] {
		edits = append(edits, xmlscan.Edit{Start: t.Start, End: t.End, Text: tag})
	}
	contentEnd, _, err := xmlscan.ElementEnd(src, t)
	if err != nil {
		return nil, err
	}
	placed := false
	for i := t.End; i < contentEnd; {
		c, err := xmlscan.Next(src, i)
		if err != nil {
			return nil, err
		}
		cend := c.End
		if c.IsElement() {
			if _, cend, err = xmlscan.ElementEnd(src, c); err != nil {
				return nil, err
			}
			switch c.Local(src) {
			case "pane":
				edits = append(edits, xmlscan.Edit{Start: c.Start, End: cend, Text: pane})
				placed = true
			case "selection":
				which := "topLeft"
				if a, ok := xmlscan.FindAttr(src, c, "pane"); ok {
					which = a.Value(src)
				}
				if !slices.Contains(fz.panes, which) {
					edits = append(edits, xmlscan.Edit{Start: c.Start, End: cend})
				}
			}
		}
		i = cend
	}
	if !placed && pane != "" {
		// pane is sheetView's first child (CT_SheetView).
		edits = append(edits, xmlscan.Edit{Start: t.End, End: t.End, Text: pane})
	}
	return edits, nil
}

// SelectViews returns views with every sheetView's tabSelected set
// (on) or removed (off); a view already in that state (any true
// spelling) is kept, "" stays "", and everything else is kept as
// written.
func SelectViews(views string, on bool) (string, error) {
	if views == "" {
		return "", nil
	}
	root, err := xmlscan.Next(views, 0)
	if err != nil {
		return "", err
	}
	if root.Kind != xmlscan.StartTag {
		return views, nil
	}
	contentEnd, _, err := xmlscan.ElementEnd(views, root)
	if err != nil {
		return "", err
	}
	edit := xmlscan.AttrEdit{Name: "tabSelected", Remove: true}
	if on {
		edit = xmlscan.AttrEdit{Name: "tabSelected", Value: "1"}
	}
	var edits []xmlscan.Edit
	for i := root.End; i < contentEnd; {
		t, err := xmlscan.Next(views, i)
		if err != nil {
			return "", err
		}
		end := t.End
		if t.IsElement() {
			if _, end, err = xmlscan.ElementEnd(views, t); err != nil {
				return "", err
			}
			if t.Local(views) == "sheetView" {
				if a, ok := xmlscan.FindAttr(views, t, "tabSelected"); ok && sml.IsTrue(a.Value(views)) == on {
					i = end
					continue
				}
				tag, err := xmlscan.EditTag(views, t, edit)
				if err != nil {
					return "", err
				}
				if tag != views[t.Start:t.End] {
					edits = append(edits, xmlscan.Edit{Start: t.Start, End: t.End, Text: tag})
				}
			}
		}
		i = end
	}
	return xmlscan.Apply(views, edits)
}
