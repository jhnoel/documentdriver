package edit

import (
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// goneRefs is what the plan deleted, by the names formulas and
// hyperlinks use.
type goneRefs struct {
	// pages are the deleted pages' names; the index is into pageAt,
	// their addresses.
	pages  pageNames
	pageAt []string
	// shapes has, by page ID, the address of each deleted shape under
	// its names (sheetNames).
	shapes map[uint32]map[string]string
}

// sheetNames returns the names of shape n as a reference spells them, in
// lower case: Sheet.N, and the Name and NameU it stores.
func sheetNames(n *tree.Node) []string {
	var out []string
	if id, ok := shapeID(n); ok {
		out = append(out, "sheet."+strconv.FormatUint(uint64(id), 10))
	}
	for _, attr := range [...]string{"Name", "NameU"} {
		if v, _ := n.Attr(attr); v != "" {
			out = append(out, ascii.Lower(v))
		}
	}
	return out
}

// noteGone records that the plan deletes shape n, at address at, of page.
func (w *Workspace) noteGone(page uint32, n *tree.Node, at string) {
	if w.gone.shapes == nil {
		w.gone.shapes = map[uint32]map[string]string{}
	}
	if w.gone.shapes[page] == nil {
		w.gone.shapes[page] = map[string]string{}
	}
	for _, name := range sheetNames(n) {
		w.gone.shapes[page][name] = at
	}
}

// noteGonePage records that the plan deletes the page at address at.
func (w *Workspace) noteGonePage(at, name, nameU string) {
	i := len(w.gone.pageAt)
	w.gone.pageAt = append(w.gone.pageAt, at)
	w.gone.pages.add(name, i)
	w.gone.pages.add(nameU, i)
}

// DeadRef is what the cells of one sheet still name of what the plan
// deleted.
type DeadRef struct {
	// At is the address of the sheet: a shape, a page, a master, or
	// "document".
	At string
	// Cells are the cells, as formulas spell them, in stored order.
	Cells []string
	// Target is the address the deleted shape or page had.
	Target string
}

// DeadReferences returns the formulas and the hyperlinks into the
// drawing that name a shape or a page the plan deleted and nothing the
// drawing has now, in the order of the drawing. The drawing is read as a
// stream for it, and not at all when the plan deleted nothing.
func (w *Workspace) DeadReferences() []DeadRef {
	if len(w.gone.shapes) == 0 && len(w.gone.pageAt) == 0 {
		return nil
	}
	names := w.pageNamesNow()
	live := map[uint32]map[string]bool{}
	type holder struct{ at, target string }
	index := map[holder]int{}
	var out []DeadRef
	w.scanCells(func(c cellRef) {
		cell := ""
		for _, r := range c.named() {
			page, sheet, target := c.pageID, r.Sheet, ""
			if r.Page != "" {
				if i, s, ok := names.find(r); ok {
					page, sheet = w.doc.Pages[i].ID, s
				} else if i, _, ok := w.gone.pages.match(r.Page, r.Link); ok {
					target = w.gone.pageAt[i]
				} else {
					continue
				}
			} else if c.page == "" {
				continue // a shape of the master itself
			}
			if target == "" {
				name := ascii.Lower(sheet)
				target = w.gone.shapes[page][name]
				if i, _, ok := w.gone.pages.match(r.Page, r.Link); ok && target == "" && name != "" {
					// The page's name is another page's now, which may not
					// have the shape.
					target = w.gone.pageAt[i]
				}
				if target == "" || w.liveNames(live, page)[name] {
					continue
				}
			}
			if cell == "" {
				cell = recomputeRefName(c.key)
			}
			h := holder{c.at, target}
			i, ok := index[h]
			if !ok {
				i = len(out)
				index[h] = i
				out = append(out, DeadRef{At: c.at, Target: target})
			}
			if n := len(out[i].Cells); n == 0 || out[i].Cells[n-1] != cell {
				out[i].Cells = append(out[i].Cells, cell)
			}
		}
	})
	return out
}

// liveNames returns the names of the shapes the pages with ID page have
// now, read once into live.
func (w *Workspace) liveNames(live map[uint32]map[string]bool, page uint32) map[string]bool {
	if live[page] != nil {
		return live[page]
	}
	live[page] = map[string]bool{}
	for i := range w.doc.Pages {
		p := &w.doc.Pages[i]
		if p.ID != page || p.Part == "" {
			continue
		}
		d, err := w.core.Tree(p.Part)
		if err != nil {
			continue
		}
		d.Root().Walk(func(n *tree.Node) bool {
			if !isElem(n, vsd.ElemShape) {
				return true
			}
			if vsd.Deleted(n) {
				return false
			}
			for _, name := range sheetNames(n) {
				live[page][name] = true
			}
			return true
		})
	}
	return live[page]
}

// Detail says what the reference is, for a hazard: its cells, at most
// ten, and what they name.
func (d *DeadRef) Detail() string {
	const most = 10
	verb := " refers to "
	if len(d.Cells) > 1 {
		verb = " refer to "
	}
	cells := strings.Join(d.Cells[:min(len(d.Cells), most)], ", ")
	if n := len(d.Cells) - most; n > 0 {
		cells += " and " + strconv.Itoa(n) + " more"
	}
	return cells + verb + d.Target + ", which the plan deleted"
}
