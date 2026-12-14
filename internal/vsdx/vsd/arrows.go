package vsd

import "strconv"

// ArrowMax is the largest built-in arrowhead index Visio stores in
// BeginArrow and EndArrow.
//
// Provenance: Microsoft, "BeginArrow Cell (Line Format Section)",
// office-developer-client-docs commit
// f8c5dfed613fafd2fb8c8f9b1e43454f29517831 (the commit the MS-VSDX
// schema cache is pinned to, corpus/vsdx-schema/SOURCE.tsv),
// docs/visio/beginarrow-cell-line-format-section.md: "a number from 0
// to 45"; 0 is no arrowhead and 1 to 45 are "assorted arrowhead
// styles" of the Line dialog, which the page does not name. A custom
// line end (USE("name")) is a formula, not an index, and is not
// covered.
const ArrowMax = 45

// ArrowSizeMax is the largest BeginArrowSize or EndArrowSize: the same
// documentation's BeginArrowSize page lists 0 (very small) to 6
// (colossal).
const ArrowSizeMax = 6

// ArrowStored returns the BeginArrow or EndArrow value a plan's arrow
// writes: a name of ArrowIndex gives its index, and an index in
// canonical decimal form from 0 to ArrowMax ("13", not "013" or
// "13.0") gives itself. ok is false for anything else.
func ArrowStored(arrow string) (index string, ok bool) {
	if ix, named := ArrowIndex[arrow]; named {
		return ix, true
	}
	n, err := strconv.Atoi(arrow)
	if err != nil || n < 0 || n > ArrowMax || strconv.Itoa(n) != arrow {
		return "", false
	}
	return arrow, true
}
