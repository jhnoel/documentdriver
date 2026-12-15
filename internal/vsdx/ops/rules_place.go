package ops

import (
	"math"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// maxPlace is the largest magnitude a placement may have: a plan
// number (box, pin, from, to, dx, dy in the plan's units) or a cell a
// move writes (inches). Visio's own limit is not known; this bound is
// what read can show: a length at it stays finite in points
// (1e300 in is 7.2e301 pt) and in the sums and products that place a
// shape, while a stored PinX of 1E+307 in overflows to +Inf pt (hunt
// finding 5). Far beyond any real drawing.
const maxPlace = 1e300

// init registers the placement range rule with the
// document-independent rules.
func init() {
	extraRules = append(extraRules, checkPlaceRange)
}

// placeable reports whether v is a number within maxPlace.
func placeable(v ...float64) bool {
	for _, x := range v {
		if math.IsNaN(x) || math.Abs(x) > maxPlace {
			return false
		}
	}
	return true
}

// checkPlaceRange is the extra rule that every placement number of
// object.add (box, pin, from, to), object.set (box, from, to),
// object.move and object.duplicate (dx, dy) is within maxPlace.
func checkPlaceRange(s Spec) (string, string, bool) {
	type field struct {
		name string
		v    []float64
	}
	var fields []field
	switch v := s.(type) {
	case *ObjectAddSpec:
		fields = []field{{"box", v.Box}, {"pin", v.Pin}, {"from", v.From}, {"to", v.To}}
	case *ObjectSetSpec:
		fields = []field{{"box", v.Box}, {"from", v.From}, {"to", v.To}}
	case *ObjectMoveSpec:
		fields = []field{{"dx", []float64{v.DX}}, {"dy", []float64{v.DY}}}
	case *ObjectDuplicateSpec:
		fields = []field{{"dx", []float64{v.DX}}, {"dy", []float64{v.DY}}}
	default:
		return "", "", false
	}
	for _, f := range fields {
		if !placeable(f.v...) {
			return f.name + " is beyond the range a drawing can hold (at most 1e300 in magnitude)", f.name, true
		}
	}
	return "", "", false
}

// moveField is the plan field a moved cell answers to: dy for a y
// cell (PinY, BeginY, EndY), dx for every other.
func moveField(cell string) string {
	switch cell {
	case vsd.CellPinY, vsd.CellBeginY, vsd.CellEndY:
		return "dy"
	}
	return "dx"
}

// placeRefusal is the refusal of a write that would place shapeAddr
// beyond maxPlace: invalid_operation at field.
func placeRefusal(shapeAddr, field string) error {
	return cli.Errorf(cli.CodeInvalidOperation, field, "%s would be placed beyond the range a drawing can hold (at most 1e300 in from the origin)", shapeAddr)
}
