package ops

import (
	"math/big"
	"strings"

	"github.com/jhnoel/documentdriver/internal/vsdx/place"
)

// maxExactDigits bounds the stored values exactShift takes: a plain
// decimal of at most this many characters (Visio writes at most 17
// significant digits), so the exact sum stays small.
const maxExactDigits = 40

// exactShift returns the stored value v + plus - minus computed
// exactly, in the shortest plain decimal form ("3.09375", "-0.5",
// "0"); ok is false when any of the three is not a plain decimal
// ([-]digits[.digits], at most maxExactDigits characters), and the
// caller computes in floats. Group cells moved by a group's
// translation go through it, so moving a member into a group and back
// out gives its stored value back byte for byte (hunt3 finding 10).
func exactShift(v, plus, minus string) (string, bool) {
	sum := new(big.Rat)
	for k, s := range []string{v, plus, minus} {
		if !plainDecimal(s) {
			return "", false
		}
		r, ok := new(big.Rat).SetString(s)
		if !ok {
			return "", false
		}
		if k == 2 {
			r.Neg(r)
		}
		sum.Add(sum, r)
	}
	return decimalString(sum)
}

// plainDecimal reports whether s is [-]digits[.digits] with at least
// one digit and at most maxExactDigits characters.
func plainDecimal(s string) bool {
	if len(s) > maxExactDigits {
		return false
	}
	s = strings.TrimPrefix(s, "-")
	digits, dot := 0, false
	for i := 0; i < len(s); i++ {
		switch c := s[i]; {
		case c >= '0' && c <= '9':
			digits++
		case c == '.' && !dot:
			dot = true
		default:
			return false
		}
	}
	return digits > 0
}

// decimalString formats r, a sum of plain decimals, as its exact
// shortest decimal (the fewest places that hold it exactly, so no
// trailing zero); ok is false when r has no decimal form of at most
// maxExactDigits places.
func decimalString(r *big.Rat) (string, bool) {
	scale := big.NewInt(1)
	ten := big.NewInt(10)
	rem := new(big.Int)
	for places := 0; places <= maxExactDigits; places++ {
		if rem.Rem(scale, r.Denom()).Sign() == 0 {
			s := r.FloatString(places)
			return s, true
		}
		scale.Mul(scale, ten)
	}
	return "", false
}

// groupOrigin returns the exact lower-left corner of a group's local
// space in its container, PinX - LocPinX and PinY - LocPinY from the
// stored values pin and loc, when the group is neither turned nor
// flipped (its transform t is then that translation alone); ok is
// false otherwise or when a value is not a plain decimal.
func groupOrigin(t place.Transform, pinX, pinY, locX, locY string) ([2]string, bool) {
	if t.Angle != 0 || t.FlipX || t.FlipY {
		return [2]string{}, false
	}
	x, okX := exactShift(pinX, "0", locX)
	y, okY := exactShift(pinY, "0", locY)
	return [2]string{x, y}, okX && okY
}
