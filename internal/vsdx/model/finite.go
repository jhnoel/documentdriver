package model

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// finite reports whether every v is neither NaN nor infinite: x-x
// is 0 for every finite x and NaN for NaN and both infinities.
func finite(v ...float64) bool {
	return !slices.ContainsFunc(v, func(x float64) bool { return x-x != 0 })
}

// finitePts reports whether every point of pts is finite.
func finitePts(pts []geom.Pt) bool {
	for _, p := range pts {
		if !finite(p.X, p.Y) {
			return false
		}
	}
	return true
}

// unreadableProp returns the first property of obj whose derived
// value is not a finite number (a stored length that is finite in
// inches can overflow in points: PinX 1E+307), "" when every value
// read shows is finite. Such an object cannot be shown (JSON has no
// infinity), so the builder leaves it out with a note (contract §10).
func unreadableProp(obj *Object) string {
	switch {
	case obj.Box != nil && !finite(obj.Box.X, obj.Box.Y, obj.Box.W, obj.Box.H, obj.Box.Rot):
		return "box"
	case !finitePts(obj.Points):
		return "points"
	case obj.From != nil && !finite(obj.From.X, obj.From.Y):
		return "from"
	case obj.To != nil && !finite(obj.To.X, obj.To.Y):
		return "to"
	case obj.Line != nil && obj.Line.HasW && !finite(obj.Line.W):
		return "line"
	case obj.Shadow != nil && obj.Shadow.HasOffset && !finite(obj.Shadow.Offset[0], obj.Shadow.Offset[1]):
		return "shadow"
	}
	if obj.Paths != nil {
		for _, p := range *obj.Paths {
			if !finitePts(p.Points) {
				return "paths"
			}
		}
	}
	if tb := obj.TextBlock; tb != nil {
		if tb.HasBox && !finite(tb.Box.X, tb.Box.Y, tb.Box.W, tb.Box.H, tb.Box.Rot) {
			return "text_block"
		}
		if tb.HasMargins && !finite(tb.Margins[:]...) {
			return "text_block"
		}
	}
	for _, s := range obj.Sites {
		if !finite(s.Pt.X, s.Pt.Y) {
			return "sites"
		}
	}
	return ""
}

// dropUnreadable removes from p every object with a value that is not
// finite (unreadableProp), with a note at its address, and the
// connections of each removed connector. Its children stay: each is
// judged on its own values.
func dropUnreadable(p *Page) {
	dropped := map[string]bool{}
	kept := p.Objects[:0]
	for _, obj := range p.Objects {
		if prop := unreadableProp(obj); prop != "" {
			dropped[obj.ID] = true
			p.Notes = append(p.Notes, doc.Note{At: obj.ID, Reason: "the object is left out: its " + prop + " is not a finite number in points"})
			continue
		}
		kept = append(kept, obj)
	}
	if len(dropped) == 0 {
		return
	}
	clear(p.Objects[len(kept):])
	p.Objects = kept
	conns := p.Connections[:0]
	for _, c := range p.Connections {
		if !dropped[c.Connector] {
			conns = append(conns, c)
		}
	}
	p.Connections = conns
}

// finiteSize reports whether a page size in inches is finite in points.
func finiteSize(w, h float64) bool {
	return finite(w*vsd.PointsPerInch, h*vsd.PointsPerInch)
}
