package ops

import (
	"math"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/formula"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// The reasons followGlue leaves an end where it was, as the stale
// detail names them after "stale-connector: ".
const (
	followWhole     = "whole-shape glue"
	followOtherCell = "glue to a cell other than a connection point"
	followRoute     = "route geometry"
	followTransform = "transform cannot be derived"
	followFormula   = "formula vsdx does not evaluate"
	followEndForm   = "end formula is not the glue its Connect row names"
	followSite      = "site cannot be derived"
	followSiteStale = "site left stale"
	followChain     = "target is a moved connector"
)

// followRow is the glue of one connector end, read once from the
// page's Connect rows: the target's stored ID and cell, and how many
// rows the end has.
type followRow struct {
	toID   uint32
	toOK   bool
	toCell string
	rows   int
}

// followKey names one end of one connector by its stored ID.
type followKey struct {
	id    uint32
	begin bool
}

// followConn is one connector with the ends followGlue moves: the
// connector's address and stored ID, and for each end whether it
// follows, its glue target's address and connection point.
type followConn struct {
	addr   string
	id     uint32
	follow [2]bool
	target [2]string
	toID   [2]uint32
	point  [2]int
}

// followGlue moves the point-glued connector ends that a move,
// resize, rotation or flip of a shape left off their sites (ends,
// from edit.MoveShape, on the page of pageAddr) onto their sites'
// new positions, after every write of the op (so a group's scaled
// children are in place). The site is the target's connection point
// through its pin, LocPin, angle, flips and every group parent
// (addLocate and place.Site, as point glue places an end); the end
// is written as a point glue without a point writes it, through
// edit.SetConnectorEnds, with the end's glue formula and Connect row
// kept (only values change), the connector's transform cells
// re-evaluated (evalTransform) and Geometry1 rewritten as a
// straight line. An end is left where it was, named in stale with
// its reason, when its glue is whole-shape glue (Visio re-walks
// it), glue to another cell, its connector's geometry is a route
// (anything but one MoveTo and one LineTo), its connector's frame or
// transform cannot be derived or is bound to a formula vsdx does not
// evaluate, its end cell is not stored on the connector or holds a
// formula other than the point glue its Connect row names, its site
// cannot be derived or its target's Connections cells were left
// stale (staleCells, "<shape> <cell>" entries), or its target is
// itself a connector this call moves. Connect rows are indexed once
// and the page is walked once, so the cost is linear in the page.
// It returns the connectors it changed and the stale detail: a
// moved dynamic connector's "<address> route", a moved connector's
// dependents endsStale names, and the ends left stale.
func followGlue(ws *edit.Workspace, pageAddr string, ends []edit.MovedEnd, staleCells []string) ([]string, string, error) {
	if len(ends) == 0 {
		return nil, "", nil
	}
	pa, err := vsd.Parse(pageAddr)
	if err != nil {
		return nil, "", err
	}
	d, err := doc.Open(ws.Package())
	if err != nil {
		return nil, "", err
	}
	r := inherit.New(d)
	pg, err := addLoadPage(ws, r, pa.Container, pa.PageDup)
	if err != nil {
		return nil, "", err
	}
	rows, targets := followIndex(pg.root)
	siteStale := followStaleSites(staleCells)

	var conns []*followConn
	byID := map[uint32]*followConn{}
	var left []string
	leave := func(e edit.MovedEnd, reason string) {
		left = append(left, e.String()+" left stale (stale-connector: "+reason+")")
	}
	wanted := map[string]bool{}
	for _, e := range ends {
		row := rows[followKey{e.ID, e.Begin}]
		if row.rows != 1 || !row.toOK {
			leave(e, followOtherCell)
			continue
		}
		if row.toCell == vsd.ToCellPin {
			leave(e, followWhole)
			continue
		}
		after, ok := strings.CutPrefix(row.toCell, vsd.ToCellConnectionPfx)
		point, err := strconv.Atoi(after)
		if !ok || err != nil || point < 1 {
			leave(e, followOtherCell)
			continue
		}
		c := byID[e.ID]
		if c == nil {
			c = &followConn{addr: e.Connector, id: e.ID}
			byID[e.ID] = c
			conns = append(conns, c)
			wanted[e.Connector] = true
		}
		k := followEndIndex(e.Begin)
		c.follow[k] = true
		c.toID[k] = row.toID
		c.point[k] = point
		c.target[k] = vsd.ShapeID(pageAddr, row.toID, 1)
		wanted[c.target[k]] = true
	}
	located := addLocate(pg.root, pageAddr, wanted, r)
	part, err := connectorPagePart(ws, d, pa)
	if err != nil {
		return nil, "", err
	}
	var changed, staleParts []string
	for _, c := range conns {
		ch, stale, reason, err := followConnector(ws, r, part, pg, located, c, byID, siteStale)
		if err != nil {
			return nil, "", err
		}
		if reason != "" {
			for k, f := range c.follow {
				if f {
					leave(edit.MovedEnd{Connector: c.addr, ID: c.id, Begin: k == 0}, reason)
				}
			}
			continue
		}
		if ch {
			changed = append(changed, c.addr)
			if stale != "" {
				staleParts = append(staleParts, stale)
			}
			if targets[c.id] {
				staleParts = append(staleParts, c.addr+" moved: ends glued to it left stale (stale-connector)")
			}
		}
	}
	staleParts = append(staleParts, left...)
	return changed, strings.Join(staleParts, "; "), nil
}

// followConnector moves the followed ends of one connector onto
// their sites. It returns whether it changed anything and the
// connector's stale detail, or, writing nothing, the reason the
// connector's followed ends are left stale. An error is a failed
// write, which fails the op.
func followConnector(ws *edit.Workspace, r *inherit.Resolver, part string, pg *addPage, located map[string]addLocated, c *followConn, byID map[uint32]*followConn, siteStale map[string]bool) (bool, string, string, error) {
	loc, ok := located[c.addr]
	if !ok || !loc.ok || loc.node == nil || !moveAncestorsOK(r, loc.node) {
		return false, "", followTransform, nil
	}
	node := loc.node
	h := textShapeOf(node)
	if _, _, has := r.Cell(h, sheet.ShapeCell(vsd.CellBeginX)); !has {
		return false, "", followTransform, nil
	}
	if err := checkConnectorEditable(r, h, c.addr, "at"); err != nil {
		return false, "", followFormula, nil
	}
	inheritedMoveTo, straight := followGeometry(r, h, node)
	if !straight {
		return false, "", followRoute, nil
	}
	cur := endsCurrent{r: r, h: h}
	names := [2][2]string{{vsd.CellBeginX, vsd.CellBeginY}, {vsd.CellEndX, vsd.CellEndY}}
	var old, next [2]geom.Pt
	var gends [2]edit.GlueEnd
	for k := range 2 {
		x, okX := cur.number(names[k][0])
		y, okY := cur.number(names[k][1])
		if !okX || !okY {
			return false, "", followTransform, nil
		}
		old[k] = geom.Pt{X: x, Y: y}
		next[k] = old[k]
		gends[k] = edit.GlueEnd{X: x, Y: y, KeepFormula: true, KeepConnect: true}
		if !c.follow[k] {
			continue
		}
		if byID[c.toID[k]] != nil {
			return false, "", followChain, nil
		}
		if siteStale[c.target[k]] {
			return false, "", followSiteStale, nil
		}
		if reason := followEndCells(r, h, names[k], c.toID[k], c.point[k]); reason != "" {
			return false, "", reason, nil
		}
		site, err := addSiteView(addGlue{target: c.target[k], id: c.toID[k], point: c.point[k], hasPoint: true}, located, "at", pg.height)
		if err != nil {
			return false, "", followSite, nil
		}
		px, py, ok := addViewToParent(loc.f, site, pg.height)
		if !ok || math.IsNaN(px) || math.IsInf(px, 0) || math.IsNaN(py) || math.IsInf(py, 0) {
			return false, "", followSite, nil
		}
		next[k] = geom.Pt{X: px, Y: py}
		gends[k].X, gends[k].Y = px, py
	}
	if next == old {
		return false, "", "", nil
	}
	tr, err := evalTransform(r, h, c.addr, "at", next[0].X, next[0].Y, next[1].X, next[1].Y)
	if err != nil || math.IsNaN(tr.width) || math.IsInf(tr.width, 0) {
		return false, "", followFormula, nil
	}
	line := isLineTransform(r, h)
	if inheritedMoveTo != nil {
		if yb, _ := geometry1Y(line, tr, next[0].Y, next[1].Y); !inheritedMoveToOK(inheritedMoveTo, yb) {
			return false, "", followRoute, nil
		}
	}
	changed, err := ws.SetConnectorEnds(c.addr, edit.ConnectorEnds{
		Begin: gends[0], End: gends[1],
		PinX: tr.pinX, PinY: tr.pinY, Width: tr.width, Height: tr.height,
		LocPinX: tr.locPinX, LocPinY: tr.locPinY, Angle: tr.angle,
	})
	if err != nil {
		return false, "", "", moveEditError(err)
	}
	if ch, err := materialiseTransform(ws, r, h, c.addr, tr); err != nil {
		return false, "", "", err
	} else if ch {
		changed = true
	}
	if ch, err := writeGeometry1(ws, part, c.addr, node, line, tr, next[0].Y, next[1].Y); err != nil {
		return false, "", "", err
	} else if ch {
		changed = true
	}
	if !changed {
		return false, "", "", nil
	}
	if isDynamicConnector(r, h) {
		return true, c.addr + " route", "", nil
	}
	return true, endsStale(node, c.addr), "", nil
}

// followEndCells returns why one followed end's cells (names: its X
// and Y) cannot take a new value with their formula kept, or "": each
// must be stored on the connector (locally or as F="Inh"), and its
// formula, when it has one, must be the point glue to connection
// point of sheet toID, the glue its Connect row names, so the value
// written is what the formula computes.
func followEndCells(r *inherit.Resolver, h *inherit.Shape, names [2]string, toID uint32, point int) string {
	for _, name := range names {
		cell, origin, ok := r.Cell(h, sheet.ShapeCell(name))
		if !ok || (origin != inherit.Local && origin != inherit.Inherited) {
			return followTransform
		}
		if !cell.HasF || cell.F == "" {
			continue
		}
		g, ok := formula.GlueForm(cell.F)
		if !ok || g.Kind != formula.GluePoint || g.Sheet != toID || g.Point != point {
			return followEndForm
		}
	}
	return ""
}

// followEndIndex returns the index of an end in followConn's arrays:
// 0 for the begin, 1 for the end.
func followEndIndex(begin bool) int {
	if begin {
		return 0
	}
	return 1
}

// followIndex reads the page's Connect rows once: the glue of every
// connector end (BeginX or EndX FromCell), and the stored IDs that
// are the target of any Connect row.
func followIndex(root *tree.Node) (map[followKey]followRow, map[uint32]bool) {
	rows := map[followKey]followRow{}
	targets := map[uint32]bool{}
	for child := range root.ElementsSeq() {
		if child.Local() != vsd.ElemConnects || !vsd.IsMain(child.Space()) {
			continue
		}
		for c := range child.ElementsSeq() {
			if c.Local() != vsd.ElemConnect {
				continue
			}
			toID, toOK := connectIDOf(c, "ToSheet")
			if toOK {
				targets[toID] = true
			}
			fromCell, _ := c.Attr("FromCell")
			if fromCell != vsd.FromCellBegin && fromCell != vsd.FromCellEnd {
				continue
			}
			fromID, ok := connectIDOf(c, "FromSheet")
			if !ok {
				continue
			}
			k := followKey{fromID, fromCell == vsd.FromCellBegin}
			row := rows[k]
			row.rows++
			row.toID, row.toOK = toID, toOK
			row.toCell, _ = c.Attr("ToCell")
			rows[k] = row
		}
	}
	return rows, targets
}

// followStaleSites returns the shapes whose Connections cells an
// earlier write of the op left stale, from "<shape> <cell>" entries
// (RecomputeShape's form): their cached sites are not where the
// shape's formulas put them.
func followStaleSites(entries []string) map[string]bool {
	out := map[string]bool{}
	for _, e := range entries {
		shape, ref, ok := strings.Cut(e, " ")
		if ok && strings.HasPrefix(ref, "Connections.") {
			out[shape] = true
		}
	}
	return out
}

// followGeometry reports whether the connector's effective
// geometry is the straight line writeGeometry1 rewrites: one
// Geometry section whose rows, the shape's own over its master's
// (matched by IX, rows and sections with Del="1" removed), are one
// MoveTo then one LineTo, the LineTo stored on the shape (only
// stored rows are rewritten). A MoveTo the shape inherits is
// returned, for the caller to check that it already sits where the
// rewrite would put it. Anything else (a routed connector, an arc,
// a second path) is a route only Visio redraws.
func followGeometry(r *inherit.Resolver, h *inherit.Shape, node *tree.Node) (*tree.Node, bool) {
	type geoRow struct {
		typ   string
		node  *tree.Node
		local bool
	}
	rows := map[int]geoRow{}
	sections := map[string]bool{}
	add := func(shape *tree.Node, local bool) {
		for sec := range shape.ElementsSeq() {
			if sec.Local() != vsd.ElemSection || !vsd.IsMain(sec.Space()) {
				continue
			}
			if name, _ := sec.Attr("N"); name != vsd.SectionGeometry {
				continue
			}
			ix, _ := sec.Attr("IX")
			if del, _ := sec.Attr("Del"); del == "1" {
				delete(sections, ix)
				clear(rows)
				continue
			}
			sections[ix] = true
			for row := range sec.ElementsSeq() {
				if row.Local() != vsd.ElemRow {
					continue
				}
				ixText, _ := row.Attr("IX")
				rix, err := strconv.Atoi(ixText)
				if err != nil {
					continue
				}
				if del, _ := row.Attr("Del"); del == "1" {
					delete(rows, rix)
					continue
				}
				typ, ok := row.Attr("T")
				if !ok {
					typ = rows[rix].typ
				}
				rows[rix] = geoRow{typ: typ, node: row, local: local}
			}
		}
	}
	if ms, ok := r.MasterShape(h); ok && ms != nil && ms.Sheet != nil && ms.Sheet.Node != nil {
		add(ms.Sheet.Node, false)
	}
	add(node, true)
	if len(sections) != 1 || len(rows) != 2 {
		return nil, false
	}
	var ixs [2]int
	k := 0
	for ix := range rows {
		ixs[k] = ix
		k++
	}
	first, second := min(ixs[0], ixs[1]), max(ixs[0], ixs[1])
	moveTo, lineTo := rows[first], rows[second]
	if moveTo.typ != "MoveTo" || lineTo.typ != "LineTo" || !lineTo.local {
		return nil, false
	}
	if moveTo.local {
		return nil, true
	}
	return moveTo.node, true
}

// inheritedMoveToOK reports whether an inherited MoveTo row (a
// master's) already holds X 0 and Y y, where writeGeometry1 would
// put the shape's own MoveTo, so leaving it inherited draws the
// connector's straight line.
func inheritedMoveToOK(row *tree.Node, y float64) bool {
	okX, okY := false, false
	for c := range row.ElementsSeq() {
		if c.Local() != vsd.ElemCell {
			continue
		}
		n, _ := c.Attr("N")
		v, _ := c.Attr("V")
		f, ok := vsd.Number(v)
		switch n {
		case "X":
			okX = ok && vsd.FormatInches(f) == vsd.FormatInches(0)
		case "Y":
			okY = ok && vsd.FormatInches(f) == vsd.FormatInches(y)
		}
	}
	return okX && okY
}
