package formula

import "strings"

// SameReferences reports whether formula texts a and b differ at most
// in how their sheet prefixes are spelt: both lex into the same tokens,
// equal byte for byte except Ref, Name and Func tokens whose prefixes
// name the same sheets of this workbook (quoted or not, a 3-D span
// quoted whole or apart) before the same rest. With fold, sheet names
// are compared ignoring case (strings.EqualFold, as Rename matches
// them); without it, exactly. A prefix into another workbook must match
// byte for byte. sheet.rename uses it to keep the input's spelling of a
// formula that a plan's renames leave naming what it named.
func SameReferences(a, b string, fold bool) bool {
	if a == b {
		return true
	}
	ta, tb := Lex(a), Lex(b)
	if len(ta) != len(tb) {
		return false
	}
	for i, x := range ta {
		y := tb[i]
		if x.Kind != y.Kind {
			return false
		}
		if x.Text == y.Text {
			continue
		}
		if x.Kind != Ref && x.Kind != Name && x.Kind != Func {
			return false
		}
		if !samePrefixed(x.Text, y.Text, fold) {
			return false
		}
	}
	return true
}

// samePrefixed reports whether two qualified token texts name the same
// sheets (sameSheet) of this workbook before the same rest.
func samePrefixed(x, y string, fold bool) bool {
	px, rx, okx := SplitQualified(x)
	py, ry, oky := SplitQualified(y)
	if !okx || !oky || rx != ry || px.HasBook || py.HasBook || !px.HasSheet() || !py.HasSheet() {
		return false
	}
	return sameSheet(px.First, py.First, fold) && sameSheet(px.Last, py.Last, fold)
}

// sameSheet compares two sheet names, ignoring case with fold.
func sameSheet(x, y string, fold bool) bool {
	if fold {
		return strings.EqualFold(x, y)
	}
	return x == y
}
