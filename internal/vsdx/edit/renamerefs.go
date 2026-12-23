package edit

import (
	"fmt"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/formula"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// renameIndex is what renameRefs has to know of the drawing, kept through
// operations that only rename pages (OnlyRenames), so that a plan of many
// renames reads the drawing once.
type renameIndex struct {
	// names are the names of the pages, nil when they are to be read again.
	names *pageNames
	// cells are the cells that name a page, in the order scanPageNames
	// has them, and byPart the indexes of those of each part.
	cells  []renameCell
	byPart map[string][]int
	// byName has the indexes of the cells by nameKey of the names in them.
	byName map[string][]int
}

// renameCell is a cell that names a page, with its element once the tree
// of its part was read.
type renameCell struct {
	cellRef
	node, sheet *tree.Node
}

// nameKey returns what name shares with a subaddress that names it: the
// text before the first "/", in lower case.
func nameKey(name string) string {
	name, _, _ = strings.Cut(name, "/")
	return ascii.Lower(name)
}

// keys returns the nameKey of each page r names, once each and sorted.
func (r *cellRef) keys() []string {
	var out []string
	for _, n := range r.named() {
		if n.Page != "" {
			out = append(out, nameKey(n.Page))
		}
	}
	slices.Sort(out)
	return slices.Compact(out)
}

// OnlyRenames says whether the operations from here on do nothing but
// rename pages. While they do, RenamePage keeps what it found.
func (w *Workspace) OnlyRenames(on bool) {
	w.renaming = on
	if !on {
		w.renames = nil
	}
}

// renamesNow returns the kept index, or reads the drawing for one.
func (w *Workspace) renamesNow() *renameIndex {
	x := w.renames
	if x == nil {
		x = &renameIndex{byPart: map[string][]int{}, byName: map[string][]int{}}
		w.scanPageNames(func(c cellRef) {
			at := len(x.cells)
			x.cells = append(x.cells, renameCell{cellRef: c})
			x.byPart[c.part] = append(x.byPart[c.part], at)
			for _, k := range c.keys() {
				x.byName[k] = append(x.byName[k], at)
			}
		})
		w.renames = x
	}
	if x.names == nil {
		x.names = w.pageNamesNow()
	}
	return x
}

// renameRefs rewrites what names page i of the drawing's pages by its
// name (its Name or its NameU) to name it name: formulas and hyperlinks
// into the drawing (scanPageNames). Call it before the page is renamed. It
// returns the addresses of the page shapes and pages it rewrote, once
// each.
func (w *Workspace) renameRefs(i int, name string) ([]string, error) {
	x := w.renamesNow()
	to := func(old string, link bool) (string, bool) {
		at, n, ok := x.names.match(old, link)
		if !ok || at != i {
			return "", false
		}
		return name + old[n:], true
	}
	was := []string{nameKey(w.doc.Pages[i].Name), nameKey(w.doc.Pages[i].NameU)}
	at := slices.Concat(x.byName[was[0]], x.byName[was[1]])
	slices.Sort(at)
	var changed []string
	seen := map[string]bool{}
	gained := map[string][]int{}
	keep := w.renaming
	for _, j := range slices.Compact(at) {
		c := &x.cells[j]
		attr, change := "F", formula.MapPages
		if c.link {
			attr = "V"
			change = func(s string, to func(string, bool) (string, bool)) (string, bool) { return to(s, true) }
		}
		text, ok := change(c.text, to)
		if !ok || text == c.text {
			continue
		}
		if err := w.setRenamed(x, j, attr, text); err != nil {
			return nil, err
		}
		if !seen[c.at] && strings.HasPrefix(c.at, "page") {
			seen[c.at] = true
			changed = append(changed, c.at)
		}
		had := c.keys()
		c.text = text
		if !c.link {
			c.refs = formula.References(text)
		}
		for _, k := range c.keys() {
			if !slices.Contains(had, k) {
				gained[k] = append(gained[k], j)
			}
		}
		// The cell's text no longer names anything: read it again.
		keep = keep && len(c.named()) > 0
	}
	if !keep {
		w.renames = nil
		return changed, nil
	}
	for _, k := range was {
		x.byName[k] = slices.DeleteFunc(x.byName[k], func(j int) bool { return !slices.Contains(x.cells[j].keys(), k) })
	}
	for k, js := range gained {
		x.byName[k] = append(x.byName[k], js...)
	}
	x.names.rename(i, []string{w.doc.Pages[i].Name, w.doc.Pages[i].NameU}, name)
	if x.names.shared {
		x.names = nil
	}
	return changed, nil
}

// setRenamed writes text to attribute attr of cell j of x.
func (w *Workspace) setRenamed(x *renameIndex, j int, attr, text string) error {
	c := &x.cells[j]
	if c.node == nil {
		if err := w.locate(x, c.part); err != nil {
			return err
		}
	}
	if c.node == nil {
		return nil
	}
	if err := w.cellTarget(c.part, c.at, c.sheet).SetNodeAttr(c.node, attr, text); err != nil {
		return fmt.Errorf("vsdx edit: %s: %w", c.part, err)
	}
	return nil
}

// locate finds the elements of the cells x has in part.
func (w *Workspace) locate(x *renameIndex, part string) error {
	d, err := w.core.Tree(part)
	if err != nil {
		return fmt.Errorf("vsdx edit: %w", err)
	}
	byOrd := map[int][]int{}
	for _, j := range x.byPart[part] {
		byOrd[x.cells[j].ord] = append(byOrd[x.cells[j].ord], j)
	}
	ord := 0
	d.Root().Walk(func(n *tree.Node) bool {
		if !isElem(n, vsd.ElemCell) {
			return true
		}
		ord++
		if len(byOrd[ord]) == 0 {
			return true
		}
		el := n.Parent()
		for isElem(el, vsd.ElemRow) || isElem(el, vsd.ElemSection) {
			el = el.Parent()
		}
		for _, j := range byOrd[ord] {
			x.cells[j].node, x.cells[j].sheet = n, el
		}
		return true
	})
	return nil
}
