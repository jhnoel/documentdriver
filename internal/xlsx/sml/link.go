package sml

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

// LinkRID returns the relationship id (r:id) of element n, its namespace
// scope pushed on ns; "" for none (a hyperlink inside the workbook).
func LinkRID(ns *tree.NSStack, n *tree.Node) string {
	if id, ok := ns.AttrNS(n, NSRel, "id"); ok {
		return id
	}
	id, _ := ns.AttrNS(n, NSRelStrict, "id")
	return id
}

// PivotSource reports whether n names a pivot cache's source by sheet or
// name: a worksheetSource, or a consolidation's rangeSet, in this
// workbook (one with a relationship is in another).
func PivotSource(ns *tree.NSStack, n *tree.Node) bool {
	return (n.Local() == "worksheetSource" || n.Local() == "rangeSet") && LinkRID(ns, n) == ""
}
