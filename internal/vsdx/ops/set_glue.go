package ops

import (
	"errors"
	"math"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/formula"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/place"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// setEnds applies the from, to, from_glue and to_glue fields of an
// object.set to a 1-D shape (chunk OSG; run_object_set.go calls it
// for the fields given; chunk CC2 adds Visio-authored connectors).
// A free end (from/to) is placed at the view point and freed: its
// Connect row and end formula go, its V becomes the point, and
// its trigger cell is freed as for "none". A point with a glue
// writes the point and glues. A point glue
// (from_glue/to_glue "s2:2") writes the create form
// (PAR(PNT(Sheet.N!Connections.Xk, ...)) on the end's cells and a
// Connect row) and moves the end to the site, with the trigger
// _XFTRIGGER(Sheet.N!EventXFMod) V 2. Whole-shape glue ("s2")
// writes the _WALKGLUE form and a ToCell PinX ToPart 3 Connect
// row when the connector is from a master with Visio's dynamic
// glue cells, the cached end at the midpoint of the target's box
// edge facing the other end; otherwise operation_failed at the
// glue field. "none" frees the end and keeps its V. The transform
// cells are re-evaluated over the closed evaluator (decision c-R):
// every cell whose formula is CC1-evaluable gets its new V with
// F kept (Inh materialised with F="Inh"), and Geometry1 is
// rewritten as the straight two-point line. A dynamic free-end
// write reports stale-values "<address> route". Changed is the
// shape's address, or nothing for an identity write. Stale names
// a dependent the write did not rewrite ("" when there is none),
// for apply's stale-values report.
func setEnds(ws *edit.Workspace, s *ObjectSetSpec, aliases map[string]string, units string) ([]string, string, error) {
	if s.From == nil && s.To == nil && s.FromGlue == nil && s.ToGlue == nil {
		return nil, "", nil
	}
	shapeAddr, err := resolveShape(s.At, aliases)
	if err != nil {
		return nil, "", err
	}
	a, err := vsd.Parse(shapeAddr)
	if err != nil {
		return nil, "", cli.Errorf(cli.CodeNotFound, "at", "%s", err)
	}
	d, err := doc.Open(ws.Package())
	if err != nil {
		return nil, "", err
	}
	if d.Kind == doc.Stencil {
		return nil, "", cli.Errorf(cli.CodeOperationFailed, "at", "%s is in a stencil: stencils cannot be edited", shapeAddr)
	}
	// A from with a from_glue (and a to with a to_glue) is accepted,
	// as pptx does: the end is written at the point and glued.
	if s.From != nil && !addFinite(s.From) {
		return nil, "", cli.Errorf(cli.CodeOperationFailed, "from", "from must hold finite numbers")
	}
	if s.To != nil && !addFinite(s.To) {
		return nil, "", cli.Errorf(cli.CodeOperationFailed, "to", "to must hold finite numbers")
	}
	pageAddr := vsd.PageID(a.Container, a.PageDup)
	beginReq, err := parseEndRequest(s.From, s.FromGlue, aliases, pageAddr, a.Container, a.PageDup, "from_glue")
	if err != nil {
		return nil, "", err
	}
	endReq, err := parseEndRequest(s.To, s.ToGlue, aliases, pageAddr, a.Container, a.PageDup, "to_glue")
	if err != nil {
		return nil, "", err
	}
	r := inherit.New(d)
	pg, err := addLoadPage(ws, r, a.Container, a.PageDup)
	if err != nil {
		return nil, "", err
	}
	wanted := map[string]bool{shapeAddr: true}
	for _, req := range []endRequest{beginReq, endReq} {
		if req.glued {
			wanted[req.glue.target] = true
		}
	}
	located := addLocate(pg.root, pageAddr, wanted, r)
	loc, ok := located[shapeAddr]
	if !ok {
		return nil, "", cli.Errorf(cli.CodeNotFound, "at", "no shape %s: not found", shapeAddr)
	}
	if !loc.ok {
		return nil, "", cli.Errorf(cli.CodeOperationFailed, "at", "%s has no readable transform", shapeAddr)
	}
	node := findEndsNode(pg.root, a)
	if node == nil {
		return nil, "", cli.Errorf(cli.CodeNotFound, "at", "no shape %s: not found", shapeAddr)
	}
	if err := nodeRefusal(r, node, shapeAddr, "at", false); err != nil {
		return nil, "", err
	}
	h := addHead(node, 0, false)
	if _, _, has := r.Cell(h, sheet.ShapeCell(vsd.CellBeginX)); !has {
		return nil, "", cli.Errorf(cli.CodeOperationFailed, "at", "%s is not a 1-D shape: from/to and glue apply to a connector", shapeAddr)
	}
	cur := endsCurrent{r: r, h: h, node: node}
	beginX, ok := cur.number(vsd.CellBeginX)
	if !ok {
		return nil, "", endsCellRefusal(shapeAddr, vsd.CellBeginX)
	}
	beginY, ok := cur.number(vsd.CellBeginY)
	if !ok {
		return nil, "", endsCellRefusal(shapeAddr, vsd.CellBeginY)
	}
	endX, ok := cur.number(vsd.CellEndX)
	if !ok {
		return nil, "", endsCellRefusal(shapeAddr, vsd.CellEndX)
	}
	endY, ok := cur.number(vsd.CellEndY)
	if !ok {
		return nil, "", endsCellRefusal(shapeAddr, vsd.CellEndY)
	}
	if err := beginReq.glue.resolvePoint(located, "from_glue", pg.height); err != nil {
		return nil, "", err
	}
	if err := endReq.glue.resolvePoint(located, "to_glue", pg.height); err != nil {
		return nil, "", err
	}
	scale := 1.0
	if units == "in" {
		scale = vsd.PointsPerInch
	}
	curBeginView := place.Point(loc.f, beginX, beginY, pg.height)
	curEndView := place.Point(loc.f, endX, endY, pg.height)
	// An end the plan gives as read shows it writes nothing (CC4,
	// docs/contract.md: read's output sent back is a no-op): a
	// point equal to the shown end, in read's rounding, with no
	// glue given keeps the end's glue; a glue equal to the end's
	// current glue, alone or with the shown point, is unchanged
	// when the end already stores Visio's glue formulas. A
	// Connector with the Connect row but no formula (V5 stores
	// none) is a real write for its glue, not an identity.
	if endUnchanged(beginReq, s.From, s.FromGlue, curBeginView, scale, func() bool {
		return glueUnchanged(pg.root, a.Shape, true, beginReq, cur)
	}) {
		beginReq = endRequest{}
	}
	if endUnchanged(endReq, s.To, s.ToGlue, curEndView, scale, func() bool {
		return glueUnchanged(pg.root, a.Shape, false, endReq, cur)
	}) {
		endReq = endRequest{}
	}
	if !beginReq.present && !endReq.present {
		return nil, "", nil
	}
	if beginReq.pointGiven || endReq.pointGiven {
		field := "from"
		if !beginReq.pointGiven {
			field = "to"
		}
		if err := scaledRefusal(r, d, a.Container, a.PageDup, pageAddr, field); err != nil {
			return nil, "", err
		}
	}
	beginView, endView := curBeginView, curEndView
	var beginSite, endSite geom.Pt
	var beginHasSite, endHasSite bool
	if beginReq.pointGiven {
		beginView = geom.Pt{X: s.From[0] * scale, Y: s.From[1] * scale}
		if beginReq.glued && beginReq.glue.hasPoint {
			beginSite, err = addEndView(nil, true, beginReq.glue, located, "from", "from_glue", pg.height, scale)
			if err != nil {
				return nil, "", err
			}
			beginHasSite = true
		}
	} else if beginReq.glued && beginReq.glue.hasPoint {
		beginView, err = addEndView(nil, true, beginReq.glue, located, "from", "from_glue", pg.height, scale)
		if err != nil {
			return nil, "", err
		}
	}
	if endReq.pointGiven {
		endView = geom.Pt{X: s.To[0] * scale, Y: s.To[1] * scale}
		if endReq.glued && endReq.glue.hasPoint {
			endSite, err = addEndView(nil, true, endReq.glue, located, "to", "to_glue", pg.height, scale)
			if err != nil {
				return nil, "", err
			}
			endHasSite = true
		}
	} else if endReq.glued && endReq.glue.hasPoint {
		endView, err = addEndView(nil, true, endReq.glue, located, "to", "to_glue", pg.height, scale)
		if err != nil {
			return nil, "", err
		}
	}
	if beginReq.isWhole() {
		if !hasDynamicMaster(r, h) {
			return nil, "", wholeGlueRefusal(d, r, shapeAddr, "from_glue", *s.FromGlue, beginReq.glue, located, pg.height)
		}
		if beginReq.pointGiven {
			if err := validateGlueTarget(beginReq.glue, located, "from_glue"); err != nil {
				return nil, "", err
			}
		} else {
			beginView, err = wholeEndView(beginReq.glue, located, endView, "from_glue", pg.height)
			if err != nil {
				return nil, "", err
			}
		}
	}
	if endReq.isWhole() {
		if !hasDynamicMaster(r, h) {
			return nil, "", wholeGlueRefusal(d, r, shapeAddr, "to_glue", *s.ToGlue, endReq.glue, located, pg.height)
		}
		if endReq.pointGiven {
			if err := validateGlueTarget(endReq.glue, located, "to_glue"); err != nil {
				return nil, "", err
			}
		} else {
			endView, err = wholeEndView(endReq.glue, located, beginView, "to_glue", pg.height)
			if err != nil {
				return nil, "", err
			}
		}
	}
	if err := checkConnectorEditable(r, h, shapeAddr, endsCheckField(beginReq, endReq)); err != nil {
		return nil, "", err
	}
	beginEnd, err := desiredEnd(beginReq, cur, loc, beginView, pg.height, vsd.CellBeginX, vsd.CellBeginY, "from", true)
	if err != nil {
		return nil, "", err
	}
	endEnd, err := desiredEnd(endReq, cur, loc, endView, pg.height, vsd.CellEndX, vsd.CellEndY, "to", false)
	if err != nil {
		return nil, "", err
	}
	tr, err := evalTransform(r, h, shapeAddr, endsCheckField(beginReq, endReq), beginEnd.X, beginEnd.Y, endEnd.X, endEnd.Y)
	if err != nil {
		return nil, "", err
	}
	if beginEnd.X == beginX && beginEnd.Y == beginY && endEnd.X == endX && endEnd.Y == endY {
		// Ends unchanged (for example "none" with its V
		// kept): the cached transform and Geometry1 stay
		// byte for byte, so re-evaluation drift must not
		// write. The current transform is the stored one.
		tr = endOfConnector{pinX: loc.t.PinX, pinY: loc.t.PinY, width: loc.t.Width, height: loc.t.Height, locPinX: loc.t.LocPinX, locPinY: loc.t.LocPinY, angle: loc.t.Angle, present: true}
	}
	if math.IsNaN(tr.width) || math.IsInf(tr.width, 0) {
		return nil, "", cli.Errorf(cli.CodeOperationFailed, "to", "the connector ends cannot form a 1-D transform")
	}
	desired := edit.ConnectorEnds{
		Begin: beginEnd, End: endEnd,
		PinX: tr.pinX, PinY: tr.pinY, Width: tr.width, Height: tr.height,
		LocPinX: tr.locPinX, LocPinY: tr.locPinY, Angle: tr.angle,
	}
	if err := checkEndFormulas(shapeAddr, endsFieldFor(beginReq, true), beginEnd, cur, vsd.CellBeginX, vsd.CellBeginY); err != nil {
		return nil, "", err
	}
	if err := checkEndFormulas(shapeAddr, endsFieldFor(endReq, false), endEnd, cur, vsd.CellEndX, vsd.CellEndY); err != nil {
		return nil, "", err
	}
	changed, err := ws.SetConnectorEnds(shapeAddr, desired)
	if err != nil {
		if errors.Is(err, edit.ErrNotFound) {
			return nil, "", cli.Errorf(cli.CodeNotFound, "at", "%s", err)
		}
		if _, ok := errors.AsType[*edit.Unreadable](err); ok {
			return nil, "", err
		}
		return nil, "", cli.Errorf(cli.CodeInternal, "", "%v", err)
	}
	part, err := connectorPagePart(ws, d, a)
	if err != nil {
		return nil, "", err
	}
	if c, err := materialiseTransform(ws, r, h, shapeAddr, tr); err != nil {
		return nil, "", err
	} else if c {
		changed = true
	}
	if beginReq.present {
		if beginReq.glued {
			if c, err := writeTriggerGlue(ws, r, h, shapeAddr, cellBegTrigger, beginReq.glue.id); err != nil {
				return nil, "", err
			} else if c {
				changed = true
			}
		} else {
			if c, err := freeTrigger(ws, part, r, h, shapeAddr, cellBegTrigger, node); err != nil {
				return nil, "", err
			} else if c {
				changed = true
			}
		}
	}
	if endReq.present {
		if endReq.glued {
			if c, err := writeTriggerGlue(ws, r, h, shapeAddr, cellEndTrigger, endReq.glue.id); err != nil {
				return nil, "", err
			} else if c {
				changed = true
			}
		} else {
			if c, err := freeTrigger(ws, part, r, h, shapeAddr, cellEndTrigger, node); err != nil {
				return nil, "", err
			} else if c {
				changed = true
			}
		}
	}
	if beginEnd.X != beginX || beginEnd.Y != beginY || endEnd.X != endX || endEnd.Y != endY {
		if c, err := writeGeometry1(ws, part, shapeAddr, node, isLineTransform(r, h), tr, beginEnd.Y, endEnd.Y); err != nil {
			return nil, "", err
		} else if c {
			changed = true
		}
	}
	if !changed {
		return nil, "", nil
	}
	var staleParts []string
	if beginEnd.X != beginX || beginEnd.Y != beginY || endEnd.X != endX || endEnd.Y != endY {
		if isDynamicConnector(r, h) {
			staleParts = append(staleParts, shapeAddr+" route")
		} else if s := endsStale(node, shapeAddr); s != "" {
			staleParts = append(staleParts, s)
		}
	}
	if beginReq.pointGiven && beginReq.glued && endOffSite(beginReq, beginSite, beginHasSite, beginView, located, pg.height) {
		staleParts = append(staleParts, shapeAddr+" begin left stale (stale-connector)")
	}
	if endReq.pointGiven && endReq.glued && endOffSite(endReq, endSite, endHasSite, endView, located, pg.height) {
		staleParts = append(staleParts, shapeAddr+" end left stale (stale-connector)")
	}
	return []string{shapeAddr}, strings.Join(staleParts, "; "), nil
}

// endUnchanged reports whether one end's request asks for nothing
// read does not already show: a point with no glue field equal to
// cur (the end as read shows it, in read's rounding: see
// shownPoint), whatever glue the end has, which it keeps; or a
// glue for which same reports true, given alone or with a point
// equal to cur. "none" is never unchanged here: freeing an end is
// setEnds' own write, an identity there when the end is free.
func endUnchanged(req endRequest, point []float64, glue *string, cur geom.Pt, scale float64, same func() bool) bool {
	if !req.present {
		return false
	}
	if req.pointGiven && !shownPoint(cur, point, scale) {
		return false
	}
	if glue == nil {
		return req.pointGiven
	}
	return req.glued && same()
}

// shownPoint reports whether the plan point p (in the plan's units,
// scale points each) is cur, a view point in points, as read shows
// it in the plan's units: each coordinate equal in read's form
// (shownLength), two decimals in points, every digit in inches.
func shownPoint(cur geom.Pt, p []float64, scale float64) bool {
	return len(p) == 2 && shownLength(p[0], scale, cur.X) && shownLength(p[1], scale, cur.Y)
}

// glueUnchanged reports whether the glue req asks for on one end
// (the begin end when begin) of the connector with stored ID shape
// is the end's current glue in full: the Connect row names the same
// target and connection point (or the whole shape), and the end's X
// and Y cells already hold the glue formula vsdx would write.
func glueUnchanged(root *tree.Node, shape uint32, begin bool, req endRequest, cur endsCurrent) bool {
	if !req.glued {
		return false
	}
	target, point, whole, present := currentGlue(root, shape, begin)
	if !present || target != req.glue.id || whole != req.isWhole() || (!whole && point != req.glue.point) {
		return false
	}
	want := glueFormula(req.glue.id, req.glue.point)
	xName, yName := vsd.CellEndX, vsd.CellEndY
	if begin {
		xName, yName = vsd.CellBeginX, vsd.CellBeginY
	}
	if req.isWhole() {
		want = walkFormula(begin)
	}
	xf, _ := cur.formula(xName)
	yf, _ := cur.formula(yName)
	return xf == want && yf == want
}

// wholeEndView returns the cached whole-glue end of one request
// as a view point: the midpoint of the target's box edge facing
// other. A missing target is not_found at the glue field, an
// unreadable target operation_failed there.
func wholeEndView(g addGlue, located map[string]addLocated, other geom.Pt, field string, height float64) (geom.Pt, error) {
	loc, ok := located[g.target]
	if !ok {
		return geom.Pt{}, cli.Errorf(cli.CodeNotFound, field, "no shape %s: not found", g.target)
	}
	if !loc.ok {
		return geom.Pt{}, cli.Errorf(cli.CodeOperationFailed, field, "%s has no readable transform", g.target)
	}
	return wholeEdgeView(loc, other, height), nil
}

// materialiseTransform materialises every transform cell the
// shape does not store locally (its effective origin is the
// master) whose re-evaluated value differs from the effective
// value, as a local F="Inh" cell. It reports whether it
// changed anything.
func materialiseTransform(ws *edit.Workspace, r *inherit.Resolver, h *inherit.Shape, shapeAddr string, tr endOfConnector) (bool, error) {
	changed := false
	for _, w := range []struct {
		name  string
		value float64
	}{
		{vsd.CellPinX, tr.pinX}, {vsd.CellPinY, tr.pinY},
		{vsd.CellWidth, tr.width}, {vsd.CellHeight, tr.height},
		{vsd.CellLocPinX, tr.locPinX}, {vsd.CellLocPinY, tr.locPinY},
		{vsd.CellAngle, tr.angle},
	} {
		cell, origin, ok := r.Cell(h, sheet.ShapeCell(w.name))
		if !ok || origin != inherit.Master {
			continue
		}
		cur, _ := vsd.Number(cell.V)
		formatted := vsd.FormatInches(w.value)
		if vsd.FormatInches(cur) == formatted {
			continue
		}
		if err := ws.SetCells(shapeAddr, []edit.Cell{{N: w.name, V: formatted, F: vsd.FormulaInherited}}); err != nil {
			return false, err
		}
		changed = true
	}
	return changed, nil
}

// endRequest is one end's setEnds input: a free point, a glue to a
// shape (point when hasPoint, whole otherwise), or "none". A point
// with a glue is pointGiven and glued: the end is written at the
// point and glued.
type endRequest struct {
	freePoint  bool
	freeGlue   bool
	glued      bool
	pointGiven bool
	glue       addGlue
	present    bool
}

// isWhole reports whether the request is whole-shape glue: a glue
// with no connection point.
func (req endRequest) isWhole() bool {
	return req.glued && !req.glue.hasPoint
}

// parseEndRequest parses one end's from/from_glue pair into an
// endRequest: a free point, "none", or a glue reference. A point
// with a glue (or "none") is the point with the glue (or free).
func parseEndRequest(point []float64, glue *string, aliases map[string]string, pageAddr string, container uint32, dup int, glueField string) (endRequest, error) {
	pointGiven := point != nil
	if glue == nil {
		if !pointGiven {
			return endRequest{}, nil
		}
		return endRequest{freePoint: true, pointGiven: true, present: true}, nil
	}
	raw := *glue
	if raw == "none" {
		if pointGiven {
			return endRequest{freePoint: true, pointGiven: true, present: true}, nil
		}
		return endRequest{freeGlue: true, present: true}, nil
	}
	g, err := addParseGlue(raw, aliases, pageAddr, container, dup, glueField)
	if err != nil {
		return endRequest{}, err
	}
	req := endRequest{glued: true, glue: g, present: true}
	if pointGiven {
		req.pointGiven = true
	}
	return req, nil
}

// endsFieldFor returns the plan field a formula refusal on one end
// of req is reported at: the glue field when the end is glued or
// freed with "none", otherwise the point field (from or to).
func endsFieldFor(req endRequest, begin bool) string {
	if req.glued || req.freeGlue {
		if begin {
			return "from_glue"
		}
		return "to_glue"
	}
	if begin {
		return "from"
	}
	return "to"
}

// endsCheckField returns the plan field a transform refusal of the
// ends write is reported at: the first present end's field, from
// or from_glue for the begin and to or to_glue for the end.
func endsCheckField(beginReq, endReq endRequest) string {
	if beginReq.present {
		return endsFieldFor(beginReq, true)
	}
	return endsFieldFor(endReq, false)
}

// validateGlueTarget reports the missing glue target of g as
// not_found at field, and an unreadable target as
// operation_failed there, for a whole-shape glue whose cached end
// is the point (no edge view is computed).
func validateGlueTarget(g addGlue, located map[string]addLocated, field string) error {
	loc, ok := located[g.target]
	if !ok {
		return cli.Errorf(cli.CodeNotFound, field, "no shape %s: not found", g.target)
	}
	if !loc.ok {
		return cli.Errorf(cli.CodeOperationFailed, field, "%s has no readable transform", g.target)
	}
	return nil
}

// endOffSite reports whether the end written at point is stale
// against its glue: a point glue farther than GlueTolerance from
// its site, or a whole-shape glue farther than GlueTolerance
// outside its target's box. A site or box that cannot be derived
// is not stale.
func endOffSite(req endRequest, site geom.Pt, hasSite bool, point geom.Pt, located map[string]addLocated, height float64) bool {
	if req.glue.hasPoint {
		if !hasSite {
			return false
		}
		return math.Hypot(point.X-site.X, point.Y-site.Y) > place.GlueTolerance
	}
	loc, ok := located[req.glue.target]
	if !ok || !loc.ok {
		return false
	}
	box, err := place.Box(loc.f, loc.t, height)
	if err != nil {
		return false
	}
	inv, ok := box.Matrix().Invert()
	if !ok {
		return false
	}
	local := inv.Apply(point)
	dx, dy := 0.0, 0.0
	if local.X < 0 {
		dx = -local.X
	} else if local.X > box.W {
		dx = local.X - box.W
	}
	if local.Y < 0 {
		dy = -local.Y
	} else if local.Y > box.H {
		dy = local.Y - box.H
	}
	return math.Hypot(dx, dy) > place.GlueTolerance
}

// endsCurrent reads a connector's effective cells through the
// resolver: numbers and formulas. node, when set, is the connector's
// Shape element, so an end bound to its group's size can be told
// (groupSizeBound).
type endsCurrent struct {
	r    *inherit.Resolver
	h    *inherit.Shape
	node *tree.Node
}

// number returns the effective number of the shape-level cell name.
func (c endsCurrent) number(name string) (float64, bool) {
	cell, _, ok := c.r.Cell(c.h, sheet.ShapeCell(name))
	if !ok {
		return 0, false
	}
	return vsd.Number(cell.V)
}

// formula returns the effective formula of the shape-level cell
// name and whether it has one.
func (c endsCurrent) formula(name string) (string, bool) {
	cell, _, ok := c.r.Cell(c.h, sheet.ShapeCell(name))
	if !ok || !cell.HasF {
		return "", false
	}
	return cell.F, true
}

// endsCellRefusal refuses an ends write whose target end cell
// cannot be read: the cell is named.
func endsCellRefusal(shapeAddr, cell string) error {
	return cli.Errorf(cli.CodeOperationFailed, "at", "%s %s is not stored", shapeAddr, cell)
}

// findEndsNode returns the shape a names in the page tree (the
// dup-th shape of its stored ID, in document order), or nil. It
// walks once and keeps no per-shape structure.
func findEndsNode(root *tree.Node, a vsd.Address) *tree.Node {
	var found *tree.Node
	seen := 0
	root.Walk(func(n *tree.Node) bool {
		if found != nil {
			return false
		}
		if n.Kind() != tree.ElementNode || n.Local() != vsd.ElemShape || !vsd.IsMain(n.Space()) {
			return true
		}
		if vsd.Deleted(n) {
			return false
		}
		idText, ok := n.Attr("ID")
		if !ok {
			return true
		}
		id, err := strconv.ParseUint(idText, 10, 32)
		if err != nil || uint32(id) != a.Shape {
			return true
		}
		seen++
		if seen == a.Dup {
			found = n
		}
		return true
	})
	return found
}

// walkGlueFormula is the _WALKGLUE formula prefix of a dynamic
// connector end, which a point glue or a free end replaces
// (edit/delete.go carries the same spelling).
const walkGlueFormula = "_WALKGLUE"

// desiredEnd builds one end's desired state: an unchanged end keeps
// its stored coordinates, formula and Connect rows; a free point or
// "none" frees it; a point glue writes the PAR(PNT(...)) formula;
// a whole-shape glue writes the _WALKGLUE formula and targets the
// whole shape. A point with a glue writes the point and the glue.
// Begin reports whether the end is the begin. Coordinates are
// parent inches.
func desiredEnd(req endRequest, cur endsCurrent, loc addLocated, view geom.Pt, height float64, xName, yName, pointField string, begin bool) (edit.GlueEnd, error) {
	if !req.present {
		x, _ := cur.number(xName)
		y, _ := cur.number(yName)
		return edit.GlueEnd{X: x, Y: y, KeepFormula: true, KeepConnect: true}, nil
	}
	if req.freeGlue {
		x, _ := cur.number(xName)
		y, _ := cur.number(yName)
		return edit.GlueEnd{X: x, Y: y}, nil
	}
	x, y, ok := addViewToParent(loc.f, view, height)
	if !ok {
		return edit.GlueEnd{}, cli.Errorf(cli.CodeOperationFailed, pointField, "the end cannot be placed")
	}
	if req.glued {
		if req.isWhole() {
			return edit.GlueEnd{X: x, Y: y, Glue: true, Whole: true, Target: req.glue.id, Formula: walkFormula(begin)}, nil
		}
		return edit.GlueEnd{X: x, Y: y, Glue: true, Target: req.glue.id, Point: req.glue.point, Formula: glueFormula(req.glue.id, req.glue.point)}, nil
	}
	return edit.GlueEnd{X: x, Y: y}, nil
}

// glueFormula returns the point-glue formula of one end:
// PAR(PNT(Sheet.Target!Connections.XPoint,Sheet.Target!Connections.YPoint)),
// the create form of emit.ConnectorXML.
func glueFormula(target uint32, point int) string {
	id := strconv.FormatUint(uint64(target), 10)
	p := strconv.Itoa(point)
	return "PAR(PNT(Sheet." + id + "!Connections.X" + p + ",Sheet." + id + "!Connections.Y" + p + "))"
}

// isGlueFormula reports whether f is a glue formula this chunk
// replaces: PAR(PNT(...)) or _WALKGLUE(...).
func isGlueFormula(f string) bool {
	return strings.HasPrefix(f, "PAR(PNT(") || strings.HasPrefix(f, walkGlueFormula)
}

// checkEndFormulas refuses writing an end whose current X or Y
// formula is outside the allow list, is not a glue formula this
// chunk replaces and is not bound to the connector's group's size
// (groupSizeBound, replaced by the value), in the formula refusal
// form at field. An end
// whose desired value and formula already match is not written, so
// it passes as an identity.
func checkEndFormulas(shapeAddr, field string, end edit.GlueEnd, cur endsCurrent, xName, yName string) error {
	if end.KeepFormula {
		return nil
	}
	for _, tc := range []struct {
		name  string
		value float64
	}{
		{xName, end.X}, {yName, end.Y},
	} {
		current, _ := cur.number(tc.name)
		f, has := cur.formula(tc.name)
		if current == tc.value && ((has && f == end.Formula) || (!has && end.Formula == "")) && !end.KeepFormula {
			continue
		}
		if !has || f == "" || formula.Allowed(f) || isGlueFormula(f) || groupSizeBound(cur.r, cur.node, tc.name) {
			continue
		}
		return placementRefusal(cur.r, cur.node, shapeAddr, field, formulaCell{name: tc.name, formula: f})
	}
	return nil
}

// endsStale names the connector's cells (other than the ends, the
// transform cells and the Geometry X/Y cells this write rewrites)
// whose formula reads a moved end or transform cell, for the
// stale-values report, or "" when there are none.
func endsStale(node *tree.Node, shapeAddr string) string {
	var out []string
	node.Walk(func(n *tree.Node) bool {
		if len(out) >= 10 || n.Kind() != tree.ElementNode || n.Local() != vsd.ElemCell || !vsd.IsMain(n.Space()) {
			return true
		}
		name, _ := n.Attr("N")
		switch name {
		case vsd.CellBeginX, vsd.CellBeginY, vsd.CellEndX, vsd.CellEndY,
			vsd.CellPinX, vsd.CellPinY, vsd.CellWidth, vsd.CellHeight,
			vsd.CellLocPinX, vsd.CellLocPinY, vsd.CellAngle, "X", "Y":
			return true
		}
		f, ok := n.Attr("F")
		if !ok {
			return true
		}
		for _, ref := range []string{"BeginX", "BeginY", "EndX", "EndY", "PinX", "PinY", "Width", "Angle"} {
			if strings.Contains(f, ref) {
				out = append(out, shapeAddr+" "+name)
				break
			}
		}
		return true
	})
	if len(out) == 0 {
		return ""
	}
	return strings.Join(out, ", ") + " left stale"
}
