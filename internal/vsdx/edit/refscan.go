package edit

import (
	"slices"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/formula"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// cellRef is a cell that refers to shapes or pages by name: a formula
// with such references, or the SubAddress of a hyperlink into this
// drawing (link).
type cellRef struct {
	part string
	// at is the address of the sheet that holds the cell: a shape
	// ("page0/s5", "master2/s5"), a page, a master, or "document".
	at string
	// page is the page the cell is on, by its part ("" in a master or
	// the document part): what a reference without a page is to.
	page   string
	pageID uint32
	key    sheet.Key
	// ord is the cell's place among the Cell elements of the part.
	ord int
	// text is the formula, or the SubAddress.
	text string
	link bool
	refs []formula.Named
}

// scanCells calls visit for every cell of the drawing that refers to a
// shape or a page by name, in the working copy: the page parts, then
// pages.xml, the masters and the document part. Each part is read as a
// stream and none is kept, and a part that cannot be read ends at its
// fault: what it names further on is unknown.
func (w *Workspace) scanCells(visit func(cellRef)) {
	w.eachScan(func(c *cellScan) {
		c.visit = visit
		w.scanPart(c.part, c)
	})
}

// scanPageNames is scanCells for the cells that name a page. It keeps
// what it found in a part the plan has not changed, so a plan that
// renames many pages reads each such part once.
func (w *Workspace) scanPageNames(visit func(cellRef)) {
	w.eachScan(func(c *cellScan) {
		pt, err := w.pkg.Part(c.part)
		if err != nil {
			return
		}
		modified, err := pt.Modified()
		if err != nil {
			return
		}
		refs, kept := w.pageRefs[c.at+c.part]
		if modified || !kept {
			refs = nil
			c.visit = func(r cellRef) {
				if slices.ContainsFunc(r.named(), func(n formula.Named) bool { return n.Page != "" }) {
					refs = append(refs, r)
				}
			}
			w.scanPart(c.part, c)
		}
		if !modified && !kept {
			if w.pageRefs == nil {
				w.pageRefs = map[string][]cellRef{}
			}
			w.pageRefs[c.at+c.part] = refs
		}
		for _, r := range refs {
			visit(r)
		}
	})
}

// eachScan calls scan with the visitor of each part scanCells reads, in
// its order.
func (w *Workspace) eachScan(scan func(*cellScan)) {
	r := inherit.New(w.doc)
	counts := map[uint32]int{}
	for i := range w.doc.Pages {
		p := &w.doc.Pages[i]
		counts[p.ID]++
		if p.Part != "" {
			scan(&cellScan{part: p.Part, at: vsd.PageID(p.ID, counts[p.ID]), page: p.Part, pageID: p.ID, res: r})
		}
	}
	if w.pagesPart != "" {
		scan(&cellScan{pages: w.doc.Pages, part: w.pagesPart, at: "document", res: r})
	}
	for i := range w.doc.Masters {
		if m := &w.doc.Masters[i]; m.Part != "" {
			scan(&cellScan{part: m.Part, at: vsd.MasterID(m.ID), res: r})
		}
	}
	if part := w.relatedPart(ctypes.RelMasters); part != "" {
		scan(&cellScan{part: part, at: "document", res: r})
	}
	scan(&cellScan{part: w.doc.Part, at: "document", res: r})
}

// relatedPart returns the first part the document part relates by
// relType, or "".
func (w *Workspace) relatedPart(relType string) string {
	rels, err := w.pkg.Rels(w.doc.Part)
	if err != nil {
		return ""
	}
	for _, rel := range rels.All() {
		if !rel.External() && ctypes.Is(rel.Type, relType) {
			if part, err := rels.TargetPart(rel); err == nil {
				return part
			}
		}
	}
	return ""
}

// scanPart streams the current content of part to v and reports whether
// v saw all of it: a missing part and one that is not well formed end the
// scan where they are, because a defect the drawing already has never
// blocks an edit elsewhere, and v may stop it.
func (w *Workspace) scanPart(part string, v tree.Visitor) bool {
	pt, err := w.pkg.Part(part)
	if err != nil {
		return false
	}
	modified, err := pt.Modified()
	if err != nil {
		return false
	}
	var text string
	if modified {
		b, err := pt.Bytes()
		if err != nil {
			return false
		}
		text = string(b)
	} else if s, ok, err := pt.OriginalString(); ok && err == nil {
		text = s
	}
	defer pt.Forget()
	return tree.ScanString(text, v) == nil
}

// openElem is an open element of a cellScan: what it adds to the
// address and the key of the cells in it.
type openElem struct {
	at, page string
	pageID   uint32
	key      sheet.Key
	// master is the master shape the open shape inherits from; its
	// Master alone is a master instance's, for the shapes in it.
	master  inherit.Shape
	inherit bool
	deleted bool
	// row is set for a Hyperlink row, whose cells are the last of links.
	row bool
}

// linkRow is a Hyperlink row being read.
type linkRow struct {
	address    string
	hasAddress bool
	sub        cellRef
	hasSub     bool
}

// cellScan is the tree.Visitor of scanCells over one part.
type cellScan struct {
	// pages are the page entries for pages.xml, whose Page elements are
	// they, and next is the next one's index.
	pages    []doc.PageEntry
	next     int
	dups     map[uint32]int
	part, at string
	page     string
	pageID   uint32
	res      *inherit.Resolver
	visit    func(cellRef)
	ns       tree.NSStack
	open     []openElem
	links    []linkRow
	ord      int
	shapes   map[uint32]int
}

// Start opens element n: a page, a master or a shape sets the address, a
// section and a row the key, and a cell is reported.
func (c *cellScan) Start(n *tree.Node) error {
	c.ns.Push(n)
	e := openElem{at: c.at, page: c.page, pageID: c.pageID, key: sheet.Key{SectionIX: -1, RowIX: -1}}
	if len(c.open) > 0 {
		e = c.open[len(c.open)-1]
		e.row = false
	}
	if vsd.IsMain(c.ns.Space(n)) {
		c.enter(n, &e)
	}
	c.open = append(c.open, e)
	return nil
}

// enter applies Visio element n to e, its own copy of its parent's
// state.
func (c *cellScan) enter(n *tree.Node, e *openElem) {
	switch n.Local() {
	case vsd.ElemPage:
		// The page list and the part's Page elements are in one order.
		if id, ok := shapeID(n); ok && c.next < len(c.pages) && c.pages[c.next].ID == id {
			if c.dups == nil {
				c.dups = map[uint32]int{}
			}
			c.dups[id]++
			e.page, e.pageID, e.at = c.pages[c.next].Part, id, vsd.PageID(id, c.dups[id])
			c.next++
		}
	case vsd.ElemMaster:
		if id, ok := shapeID(n); ok {
			e.at = vsd.MasterID(id)
		}
	case vsd.ElemShape:
		if e.deleted = e.deleted || vsd.Deleted(n); e.deleted {
			return
		}
		if v, ok := connectID(n, "Master"); ok {
			e.master = inherit.Shape{Master: v, HasMaster: true}
			e.inherit = true
		} else {
			_, e.inherit = connectID(n, "MasterShape")
		}
		e.master.MasterShape, e.master.HasMShape = connectID(n, "MasterShape")
		if id, ok := shapeID(n); ok {
			if c.shapes == nil {
				c.shapes = map[uint32]int{}
			}
			c.shapes[id]++
			e.at = vsd.ShapeID(c.at, id, c.shapes[id])
		}
		e.key = sheet.Key{SectionIX: -1, RowIX: -1}
	case vsd.ElemSection:
		name, _ := n.Attr("N")
		e.key = sheet.Key{Section: name, SectionIX: -1, RowIX: -1}
		if name == vsd.SectionGeometry {
			e.key.SectionIX = indexOf(n, 0)
		}
	case vsd.ElemRow:
		if e.key.Row, _ = n.Attr("N"); e.key.Row == "" {
			e.key.RowIX = indexOf(n, -1)
		}
		if e.key.Section == vsd.SectionHyperlink {
			e.row = true
			c.links = append(c.links, linkRow{})
		}
	case vsd.ElemCell:
		c.cell(n, e)
	}
}

// indexOf returns the IX of n, or none when it has none that parses.
func indexOf(n *tree.Node, none int) int {
	if v, ok := n.Attr("IX"); ok {
		if ix, err := strconv.ParseInt(v, 10, 32); err == nil {
			return int(ix)
		}
	}
	return none
}

// cell reports cell n when its formula has references, and keeps the
// cells of a hyperlink for the end of its row.
func (c *cellScan) cell(n *tree.Node, e *openElem) {
	c.ord++
	if e.deleted {
		return
	}
	name, _ := n.Attr("N")
	r := cellRef{part: c.part, at: e.at, page: e.page, pageID: e.pageID, key: e.key.WithCell(name), ord: c.ord}
	if f, ok := n.Attr("F"); ok {
		if refs := formula.References(f); len(refs) > 0 {
			r.text, r.refs = f, refs
			c.visit(r)
			return
		}
	}
	if len(c.links) == 0 {
		return
	}
	link := &c.links[len(c.links)-1]
	v, ok := n.Attr("V")
	switch name {
	case vsd.CellLinkAddress:
		link.address, link.hasAddress = v, ok
	case vsd.CellLinkSubAddress:
		r.text, r.link = v, true
		link.sub, link.hasSub = r, v != ""
	}
}

// End closes the innermost element. At the end of a Hyperlink row its
// SubAddress is reported when the link is into this drawing: its
// Address, the shape's own or its master's, is empty.
func (c *cellScan) End(*tree.Node) error {
	e := c.open[len(c.open)-1]
	c.open = c.open[:len(c.open)-1]
	if e.row {
		link := c.links[len(c.links)-1]
		c.links = c.links[:len(c.links)-1]
		if link.hasSub && !link.hasAddress && e.inherit {
			if ms, ok := c.res.MasterShape(&e.master); ok && ms.Sheet != nil {
				if cell, ok := ms.Sheet.Cell(e.key.WithCell(vsd.CellLinkAddress)); ok {
					link.address = cell.V
				}
			}
		}
		if link.hasSub && link.address == "" {
			c.visit(link.sub)
		}
	}
	c.ns.Pop()
	return nil
}

// Leaf ignores text and markup outside elements.
func (c *cellScan) Leaf(*tree.Node) error { return nil }

// pageNames finds pages by name, ignoring ASCII case.
type pageNames struct {
	// byName has the index of each page under its Name and NameU, in
	// lower case; the first page with a name holds it.
	byName map[string]int
	// lens are the lengths of the names, longest first.
	lens []int
	// shared is set when two pages have one name.
	shared bool
}

// add gives index i the name.
func (p *pageNames) add(name string, i int) {
	if name = ascii.Lower(name); name == "" {
		return
	}
	if p.byName == nil {
		p.byName = map[string]int{}
	}
	if at, held := p.byName[name]; held {
		p.shared = p.shared || at != i
		return
	}
	p.byName[name] = i
	if at, held := slices.BinarySearchFunc(p.lens, len(name), func(have, want int) int { return want - have }); !held {
		p.lens = slices.Insert(p.lens, at, len(name))
	}
}

// rename gives index i, which had the names was, the name alone.
func (p *pageNames) rename(i int, was []string, name string) {
	for _, n := range was {
		delete(p.byName, ascii.Lower(n))
	}
	p.add(name, i)
}

// match returns the index of the page that name names and the length of
// that page's name in it. A subaddress (link) is a page name, or a page
// name, "/" and a shape: the longest page name that fits.
func (p *pageNames) match(name string, link bool) (int, int, bool) {
	name = ascii.Lower(name)
	if i, ok := p.byName[name]; ok || !link {
		return i, len(name), ok
	}
	for _, n := range p.lens {
		if n < len(name) && name[n] == '/' {
			if i, ok := p.byName[name[:n]]; ok {
				return i, n, true
			}
		}
	}
	return 0, 0, false
}

// find returns the index of the page a reference names and the sheet it
// names there.
func (p *pageNames) find(r formula.Named) (int, string, bool) {
	i, n, ok := p.match(r.Page, r.Link)
	if ok && n < len(r.Page) {
		return i, r.Page[n+1:], true
	}
	return i, r.Sheet, ok
}

// pageNamesNow returns the names of the drawing's pages.
func (w *Workspace) pageNamesNow() *pageNames {
	p := &pageNames{}
	for i := range w.doc.Pages {
		p.add(w.doc.Pages[i].Name, i)
		p.add(w.doc.Pages[i].NameU, i)
	}
	return p
}

// named returns the references of r, a SubAddress as one.
func (r *cellRef) named() []formula.Named {
	if r.link {
		return []formula.Named{{Page: r.text, Link: true}}
	}
	return r.refs
}
