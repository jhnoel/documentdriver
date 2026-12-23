package ops

import (
	"fmt"
	"math"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/vsdx/place"
)

// pointListMax is how many connection points an error lists.
const pointListMax = 24

// glueBox returns the view box of the glue target loc, false for a 1-D
// shape and one whose box cannot be derived: its points are on no side.
func glueBox(loc addLocated, height float64) (geom.Box, bool) {
	if !loc.ok || loc.oneD {
		return geom.Box{}, false
	}
	box, err := place.Box(loc.f, loc.t, height)
	return box, err == nil
}

// resolvePoint sets the point of a glue that names a side ("s12:top") to
// the target's connection point nearest the middle of that side of its
// box (place.Side), the lower number of two as near. It leaves a glue
// that gives the number. A target without a point on the side is
// not_found at field, and point 0 invalid_operation, with the points the
// target has.
func (g *addGlue) resolvePoint(located map[string]addLocated, field string, height float64) error {
	if !g.hasPoint || g.point > 0 {
		return nil
	}
	if err := validateGlueTarget(*g, located, field); err != nil {
		return err
	}
	loc := located[g.target]
	if g.side == "" {
		return cli.Errorf(cli.CodeInvalidOperation, field, "%s has no connection point 0, they count from 1: %s", g.target, pointList(loc, height))
	}
	best := math.Inf(1)
	if box, ok := glueBox(loc, height); ok {
		for _, pt := range loc.pts {
			side, off := place.Side(box, place.Site(loc.f, loc.t, pt.x, pt.y, height))
			if side.String() == g.side && (off < best-place.GlueTolerance || g.point == 0) {
				best, g.point = off, pt.ix+1
			}
		}
	}
	if g.point == 0 {
		return cli.Errorf(cli.CodeNotFound, field, "%s has no connection point on its %s: %s", g.target, g.side, pointList(loc, height))
	}
	return nil
}

// pointHint says how to end a connector at loc, the shape target, raw in
// the plan's field, without whole-shape glue: at a side that has a
// connection point (the right one first), else at a point by its number,
// else, without points, at a position.
func pointHint(loc addLocated, target, field, raw string, height float64) string {
	if len(loc.pts) == 0 {
		return fmt.Sprintf("%s has no connection points: give the position of the end in %q instead of %q", target, strings.TrimSuffix(field, "_glue"), field)
	}
	name := ""
	if box, ok := glueBox(loc, height); ok {
		for _, pt := range loc.pts {
			side, _ := place.Side(box, place.Site(loc.f, loc.t, pt.x, pt.y, height))
			if side != place.NoSide && (name == "" || side.String() == "right") {
				name = side.String()
			}
		}
	}
	if name == "" {
		return fmt.Sprintf("glue to a connection point, as %q", fmt.Sprintf("%s:%d", raw, loc.pts[0].ix+1))
	}
	return fmt.Sprintf("glue to a connection point or side, as %q", raw+":"+name)
}

// pointList says which connection points loc has, each with its number
// and the side it is on: "it has 1 top, 2 right, 3".
func pointList(loc addLocated, height float64) string {
	if len(loc.pts) == 0 {
		return "it has no connection points"
	}
	box, ok := glueBox(loc, height)
	var list []string
	for _, pt := range loc.pts[:min(len(loc.pts), pointListMax)] {
		item := fmt.Sprint(pt.ix + 1)
		if ok {
			if side, _ := place.Side(box, place.Site(loc.f, loc.t, pt.x, pt.y, height)); side != place.NoSide {
				item += " " + side.String()
			}
		}
		list = append(list, item)
	}
	text := "it has " + strings.Join(list, ", ")
	if more := len(loc.pts) - len(list); more > 0 {
		text += fmt.Sprintf(" and %d more", more)
	}
	return text
}
