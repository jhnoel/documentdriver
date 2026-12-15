package ops

import (
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// pageLayerState is a page's Layer section as the working tree holds
// it: the layers read shows (inherit.PageLayers), how many rows it
// leaves out and the page sheet's index.
type pageLayerState struct {
	layers  []inherit.Layer
	skipped int
	sheet   *sheet.Sheet
}

// loadPageLayers reads the Layer section of the page at page (page0,
// a resolved page address) from the working pages.xml, so a layer an
// earlier op added is seen. A missing page is not_found at at.
func loadPageLayers(ws *edit.Workspace, page string) (*pageLayerState, error) {
	a, err := vsd.Parse(page)
	if err != nil || a.Kind != vsd.KindPage || a.InMaster {
		return nil, cli.Errorf(cli.CodeOperationFailed, "at", "%s is not a page address", page)
	}
	root, err := ws.PagesRoot()
	if err != nil {
		return nil, err
	}
	elem := pageElem(root, a.Container, a.PageDup)
	if elem == nil {
		return nil, cli.Errorf(cli.CodeNotFound, "at", "no %s: not found", page)
	}
	st := &pageLayerState{}
	if ps := pageSheetOf(elem); ps != nil {
		st.sheet, _ = sheet.Index(ps)
	}
	st.layers, st.skipped = inherit.PageLayers(st.sheet)
	return st, nil
}

// setPageLayers writes want as the layers of the page at page (a
// resolved page address) and reports whether it wrote anything
// (docs/contract.md §3, Layers). The list read shows, sent back,
// writes nothing. Otherwise an entry with an index sets the members
// it gives on that layer (a new name renames it, keeping its index,
// so its members stay; NameUniv follows the name, as page.rename sets
// NameU); an entry without one is a new layer; a layer the list
// leaves out is deleted. While the kept layers keep read's order and
// new ones come last, indices stay and a new layer takes the next
// one; a list in another order renumbers the page's layers 0, 1, 2,
// ... in the list's order and rewrites every membership of the page
// that names a renumbered layer (renumberMembers). Refused,
// operation_failed: an index the page has no layer of (not_found at
// layers[i].index), a section with rows read does not show (layers),
// a name another layer of the result has (ignoring case;
// layers[i].name), a cell to write bound to a formula, deleting a
// layer an object is a member of (naming the members), deleting a
// layer below one that stays, and a membership the renumbering cannot
// rewrite (renumberMembers).
func setPageLayers(ws *edit.Workspace, r *inherit.Resolver, page string, want []LayerSpec) (bool, error) {
	st, err := loadPageLayers(ws, page)
	if err != nil {
		return false, err
	}
	if pageLayersEqual(ws.Doc(), want, st.layers) {
		return false, nil
	}
	if st.skipped > 0 {
		return false, cli.Errorf(cli.CodeOperationFailed, "layers", "%s has %d Layer rows read does not show (deleted, or with no Name): its layers are not edited in v1", page, st.skipped)
	}
	byIndex := map[int]int{} // layer index -> place in st.layers
	for i, l := range st.layers {
		byIndex[l.Index] = i
	}
	kept := map[int]bool{}
	last, sawNew, reorder := -1, false, false
	for i, l := range want {
		if l.Index == nil {
			sawNew = true
			continue
		}
		at, ok := byIndex[*l.Index]
		if !ok {
			return false, cli.Errorf(cli.CodeNotFound, cli.Index("layers", i)+".index", "%s has no layer with index %d", page, *l.Index)
		}
		if sawNew || at < last {
			reorder = true
		}
		last = at
		kept[*l.Index] = true
	}
	if err := layerNamesFree(want, st.layers, byIndex); err != nil {
		return false, err
	}
	var removed []inherit.Layer
	for _, l := range st.layers {
		if !kept[l.Index] {
			removed = append(removed, l)
		}
	}
	adding := slices.ContainsFunc(want, func(l LayerSpec) bool { return l.Index == nil })
	var refs map[int][]string
	if len(removed) > 0 || adding || reorder {
		if refs, err = pageLayerRefs(ws, r, page); err != nil {
			return false, err
		}
	}
	if err := layerRemovalRefusal(page, removed, kept, refs); err != nil {
		return false, err
	}
	if reorder {
		return true, renumberPageLayers(ws, r, page, st, want, byIndex, removed)
	}
	// A new layer takes the index after every kept layer and every
	// index an object of the page names: a stored index with no layer
	// row (which read leaves out, with a note) must not come to mean
	// the new layer.
	next := 0
	for ix := range kept {
		next = max(next, ix+1)
	}
	for ix, addrs := range refs {
		if !kept[ix] && len(addrs) > 0 {
			next = max(next, ix+1)
		}
	}
	edits, err := layerEdits(ws.Doc(), page, st, want, byIndex, func(int) int { n := next; next++; return n })
	if err != nil {
		return false, err
	}
	// Removals first: a new layer may take the index of one deleted
	// at the end.
	removals := make([]edit.LayerEdit, 0, len(removed)+len(edits))
	for _, l := range removed {
		removals = append(removals, edit.LayerEdit{IX: l.Index, Remove: true})
	}
	edits = append(removals, edits...)
	if len(edits) == 0 {
		return false, nil
	}
	return true, ws.SetLayers(page, edits)
}

// pageLayersEqual reports whether want is the list read shows, cur:
// the same layers by index in order, each given member equal to the
// layer's (a member left out is equal; a colour as layerColorIs
// compares it through d), and no new layer.
func pageLayersEqual(d *doc.Document, want []LayerSpec, cur []inherit.Layer) bool {
	if len(want) != len(cur) {
		return false
	}
	for i, l := range want {
		c := cur[i]
		if l.Index == nil || *l.Index != c.Index {
			return false
		}
		if (l.Name != nil && *l.Name != c.Name) || !boolIs(l.Visible, c.Visible) || !boolIs(l.Print, c.Print) || !boolIs(l.Lock, c.Lock) {
			return false
		}
		if l.Color != nil && len(layerColorCells(l.Color, inherit.LayerColor(d, c))) > 0 {
			return false
		}
	}
	return true
}

// layerColorCells returns the Layer cells to write so that a layer
// whose colour read shows as cur shows want: "none" is Color 255
// (none when it is stored); a colour is Color #RRGGBB when the shown
// colour differs, and ColorTrans, the percent as a fraction, when the
// shown transparency (0 when read shows none) differs. Nothing to
// write is an empty list.
func layerColorCells(want *LayerColorSpec, cur inherit.LayerPaint) []edit.Cell {
	if want.None {
		if cur.None {
			return nil
		}
		return []edit.Cell{{N: vsd.CellLayerColor, V: inherit.NoLayerColor}}
	}
	var cells []edit.Cell
	if cur.Hex != want.Hex {
		cells = append(cells, edit.Cell{N: vsd.CellLayerColor, V: want.Hex})
	}
	shown := 0.0
	if cur.Hex != "" && cur.HasTrans {
		shown = cur.Trans
	}
	if geom.FormatNum(shown) != geom.FormatNum(want.Transparency) {
		cells = append(cells, edit.Cell{N: vsd.CellLayerColorTrans, V: transFraction(want.Transparency)})
	}
	return cells
}

// transFraction returns a transparency in percent as the fraction
// Visio stores in a ...Trans cell.
func transFraction(percent float64) string {
	return strconv.FormatFloat(percent/100, 'f', -1, 64)
}

// boolIs reports whether an optional boolean is absent or equal to
// cur.
func boolIs(b *bool, cur bool) bool { return b == nil || *b == cur }

// layerNamesFree refuses (operation_failed at layers[i].name) a new
// or changed layer name that another layer of the result has, Name or
// a kept layer's NameUniv, ignoring case (casefold.Simple); names left
// as stored are not checked, so a drawing whose layers already share a
// name can still be edited.
func layerNamesFree(want []LayerSpec, cur []inherit.Layer, byIndex map[int]int) error {
	type entry struct {
		name, univ string
		changed    bool
	}
	result := make([]entry, len(want))
	for i, l := range want {
		var e entry
		if l.Index != nil {
			c := cur[byIndex[*l.Index]]
			e = entry{name: c.Name, univ: c.NameUniv}
		}
		if l.Name != nil && (l.Index == nil || *l.Name != e.name) {
			e = entry{name: *l.Name, univ: *l.Name, changed: true}
		}
		result[i] = e
	}
	for i, e := range result {
		if !e.changed {
			continue
		}
		folded := casefold.Simple(e.name)
		for j, o := range result {
			if j == i {
				continue
			}
			if casefold.Simple(o.name) == folded || casefold.Simple(o.univ) == folded {
				return cli.Errorf(cli.CodeOperationFailed, cli.Index("layers", i)+".name", "layer name %q is already used on this page", e.name)
			}
		}
	}
	return nil
}

// pageLayerRefs returns, for each layer index an object of the page
// at page names in its effective LayerMember (its own, else its
// master's, as read resolves it), the objects that name it, in
// document order. An index with no layer row is included: it is what
// read notes and leaves out.
func pageLayerRefs(ws *edit.Workspace, r *inherit.Resolver, page string) (map[int][]string, error) {
	a, err := vsd.Parse(page)
	if err != nil {
		return nil, err
	}
	_, root, err := pageContents(ws, a)
	if err != nil {
		return nil, err
	}
	refs := map[int][]string{}
	walkPageShapes(root, page, func(addr string, n *tree.Node) {
		cell, _, ok := r.Cell(textShapeOf(n), sheet.ShapeCell(vsd.CellLayerMember))
		if !ok {
			return
		}
		for tok := range inherit.MemberTokens(cell.V) {
			if ix, ok := inherit.MemberIndex(tok); ok && !slices.Contains(refs[ix], addr) {
				refs[ix] = append(refs[ix], addr)
			}
		}
	})
	return refs, nil
}

// layerRemovalRefusal refuses (operation_failed at layers) deleting
// layers removed: one whose index is below a layer that stays, which
// would leave a gap or renumber every layer above it and its members,
// and one that an object of the page is a member of (refs, from
// pageLayerRefs), naming up to ten members.
func layerRemovalRefusal(page string, removed []inherit.Layer, kept map[int]bool, refs map[int][]string) error {
	for _, l := range removed {
		for ix := range kept {
			if ix > l.Index {
				e := cli.Errorf(cli.CodeOperationFailed, "layers", "deleting %s would renumber the layers after it: v1 deletes only the last layers of a page", vsd.LayerID(page, l.Name))
				e.Hint = "keep the layer (rename it or empty it), or delete the layers after it too"
				return e
			}
		}
	}
	for _, l := range removed {
		m := refs[l.Index]
		if len(m) == 0 {
			continue
		}
		shown := m[:min(len(m), 10)]
		more := ""
		if len(m) > len(shown) {
			more = " and " + strconv.Itoa(len(m)-len(shown)) + " more"
		}
		e := cli.Errorf(cli.CodeOperationFailed, "layers", "%s has members %s%s: deleting a layer objects belong to is not done in v1", vsd.LayerID(page, l.Name), strings.Join(shown, ", "), more)
		e.Hint = "take the objects off the layer first (object.set layers)"
		return e
	}
	return nil
}

// walkPageShapes calls visit for every Shape element of the page
// contents root, groups' children included, in document order, with
// its address on page (stored ID and ~n for a repeated one).
func walkPageShapes(root *tree.Node, page string, visit func(addr string, n *tree.Node)) {
	seen := map[uint32]int{}
	root.Walk(func(n *tree.Node) bool {
		if n.Kind() != tree.ElementNode || n.Local() != vsd.ElemShape || !vsd.IsMain(n.Space()) {
			return true
		}
		id, ok := shapeIDOf(n)
		if !ok {
			return true
		}
		seen[id]++
		visit(vsd.ShapeID(page, id, seen[id]), n)
		return true
	})
}

// layerEdits builds the edits for the kept and new layers of want:
// the members that differ on each kept layer (Name and NameUniv
// together; booleans "1" or "0"), refusing a cell to write that is
// bound to a formula (the formula refusal form at layers[i]), and
// each new layer as a full row in vsd.LayerCells order with the index
// newIndex gives for its place i in want (the next index, one past
// the highest kept layer, so a layer deleted at the end is not left
// as a gap, or its place when the layers are renumbered). A kept
// layer's edit names it by its stored index; the caller renumbers
// after applying it. Color 255 (no layer
// colour) or the colour given, Status 0, Active 0, Snap 1, Glue 1,
// NameUniv the name and ColorTrans 0 or the transparency given, as
// Visio writes a layer it adds. A kept layer's colour is compared
// through d (layerColorCells).
func layerEdits(d *doc.Document, page string, st *pageLayerState, want []LayerSpec, byIndex map[int]int, newIndex func(i int) int) ([]edit.LayerEdit, error) {
	var edits []edit.LayerEdit
	for i, l := range want {
		if l.Index == nil {
			visible, printLayer, lock := true, true, false
			if l.Visible != nil {
				visible = *l.Visible
			}
			if l.Print != nil {
				printLayer = *l.Print
			}
			if l.Lock != nil {
				lock = *l.Lock
			}
			v := map[string]string{
				vsd.CellLayerName: *l.Name, vsd.CellLayerColor: "255", vsd.CellLayerStatus: "0",
				vsd.CellLayerVisible: linkBool(visible), vsd.CellLayerPrint: linkBool(printLayer),
				vsd.CellLayerActive: "0", vsd.CellLayerLock: linkBool(lock), vsd.CellLayerSnap: "1",
				vsd.CellLayerGlue: "1", vsd.CellLayerNameUniv: *l.Name, vsd.CellLayerColorTrans: "0",
			}
			if l.Color != nil && !l.Color.None {
				v[vsd.CellLayerColor] = l.Color.Hex
				v[vsd.CellLayerColorTrans] = transFraction(l.Color.Transparency)
			}
			cells := make([]edit.Cell, len(vsd.LayerCells))
			for k, n := range vsd.LayerCells {
				cells[k] = edit.Cell{N: n, V: v[n]}
			}
			edits = append(edits, edit.LayerEdit{IX: newIndex(i), Cells: cells, New: true})
			continue
		}
		c := st.layers[byIndex[*l.Index]]
		var cells []edit.Cell
		if l.Name != nil && *l.Name != c.Name {
			cells = append(cells, edit.Cell{N: vsd.CellLayerName, V: *l.Name}, edit.Cell{N: vsd.CellLayerNameUniv, V: *l.Name})
		}
		for _, f := range []struct {
			want *bool
			cur  bool
			cell string
		}{{l.Visible, c.Visible, vsd.CellLayerVisible}, {l.Print, c.Print, vsd.CellLayerPrint}, {l.Lock, c.Lock, vsd.CellLayerLock}} {
			if f.want != nil && *f.want != f.cur {
				cells = append(cells, edit.Cell{N: f.cell, V: linkBool(*f.want)})
			}
		}
		if l.Color != nil {
			cells = append(cells, layerColorCells(l.Color, inherit.LayerColor(d, c))...)
		}
		if len(cells) == 0 {
			continue
		}
		var bound []formulaCell
		for _, cell := range cells {
			stored, ok := st.sheet.Cell(sheet.IndexedRowCell(vsd.SectionLayer, -1, c.Index, cell.N))
			if ok && stored.HasF && stored.F != vsd.FormulaInherited && stored.F != vsd.FormulaNone {
				bound = append(bound, formulaCell{name: "Layer[" + strconv.Itoa(c.Index+1) + "]." + cell.N, formula: stored.F})
			}
		}
		if len(bound) > 0 {
			return nil, formulaRefusal(page, cli.Index("layers", i), bound)
		}
		edits = append(edits, edit.LayerEdit{IX: c.Index, Cells: cells})
	}
	return edits, nil
}

// setLayerMembers writes want, layer addresses, as the layers the
// shape at at (resolved through aliases) belongs to, and returns its
// address when it wrote anything (docs/contract.md §3, Layers). The
// set read shows (its layers, in any order) writes nothing, stored on
// the shape or inherited from its master. Otherwise the shape's own
// LayerMember cell is set to the layers' indices, in want's order,
// joined by ";" as Visio stores it ("" for none), overriding a
// master's value as any other cell. An address of another page is
// operation_failed and a layer the page lacks not_found, both at
// layers[i]; a container, list or callout is refused at at, and a
// local LayerMember bound to a formula in the formula refusal form at
// layers.
func setLayerMembers(ws *edit.Workspace, at string, want []string, aliases map[string]string) ([]string, error) {
	addr, err := resolveShape(at, aliases)
	if err != nil {
		return nil, err
	}
	a, err := vsd.Parse(addr)
	if err != nil {
		return nil, cli.Errorf(cli.CodeOperationFailed, "at", "%s is not a shape address", addr)
	}
	page := vsd.PageID(a.Container, a.PageDup)
	ps, err := loadPageLayers(ws, page)
	if err != nil {
		return nil, err
	}
	ixs := make([]int, len(want))
	for i, raw := range want {
		ip := cli.Index("layers", i)
		resolved, err := ResolveAlias(raw, aliases, ip)
		if err != nil {
			return nil, err
		}
		la, err := vsd.Parse(resolved)
		if err != nil || la.Kind != vsd.KindLayer {
			return nil, cli.Errorf(cli.CodeOperationFailed, ip, "%s is not a layer address", resolved)
		}
		if lp := vsd.PageID(la.Container, la.PageDup); lp != page {
			return nil, cli.Errorf(cli.CodeOperationFailed, ip, "%s is a layer of %s, not of %s's page %s", resolved, lp, addr, page)
		}
		found := false
		for _, l := range ps.layers {
			if l.Name == la.Name {
				ixs[i], found = l.Index, true
				break
			}
		}
		if !found {
			return nil, cli.Errorf(cli.CodeNotFound, ip, "%s has no layer %q", page, la.Name)
		}
	}
	st, err := loadShapeSheet(ws, a, addr)
	if err != nil {
		return nil, err
	}
	cell, _, _ := st.res.Cell(st.shape, sheet.ShapeCell(vsd.CellLayerMember))
	if sameLayerSet(ixs, shownMembers(cell.V, ps.layers)) {
		return nil, nil
	}
	if err := shapeRefusal(st.res, st.shape, addr, "at", false); err != nil {
		return nil, err
	}
	if st.shape.Sheet != nil {
		if c, ok := st.shape.Sheet.Cell(sheet.ShapeCell(vsd.CellLayerMember)); ok && c.HasF && c.F != vsd.FormulaInherited && c.F != vsd.FormulaNone {
			return nil, formulaRefusal(addr, "layers", []formulaCell{{name: vsd.CellLayerMember, formula: c.F}})
		}
	}
	toks := make([]string, len(ixs))
	for i, ix := range ixs {
		toks[i] = strconv.Itoa(ix)
	}
	if err := ws.SetCells(addr, []edit.Cell{{N: vsd.CellLayerMember, V: strings.Join(toks, ";")}}); err != nil {
		return nil, err
	}
	return []string{addr}, nil
}

// shownMembers returns the layer indices of a stored LayerMember value
// that read shows: each token that is an index of one of layers (the
// first layer with it), in stored order.
func shownMembers(v string, layers []inherit.Layer) []int {
	var out []int
	for tok := range inherit.MemberTokens(v) {
		if ix, ok := inherit.MemberIndex(tok); ok {
			if _, ok := inherit.LayerAt(layers, ix); ok {
				out = append(out, ix)
			}
		}
	}
	return out
}

// sameLayerSet reports whether a and b hold the same layer indices,
// ignoring order and repeats (membership is a set).
func sameLayerSet(a, b []int) bool {
	for _, x := range a {
		if !slices.Contains(b, x) {
			return false
		}
	}
	for _, x := range b {
		if !slices.Contains(a, x) {
			return false
		}
	}
	return true
}
