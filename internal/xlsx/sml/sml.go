// Package sml is the SpreadsheetML vocabulary every xlsx package shares:
// the namespaces, the small attribute grammars (indexes, booleans), the
// _xHHHH_ string escape, and readers of the workbook's sheet and defined
// name entries and of a table part, over trees their callers parsed.
//
// It is a leaf: it imports the tree, opc, ctypes and formula packages
// and no other xlsx package, so the integrity check can use it without
// depending on the sheet scanner it checks. It never parses a part (no
// Part.Tree or tree.Parse*): callers in archtest's xlsxTreeFiles do, and
// pass nodes here.
package sml

import (
	"math"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// The namespaces of SpreadsheetML parts, Transitional and Strict.
const (
	// NSMain is the Transitional SpreadsheetML main namespace.
	NSMain = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
	// NSStrict is the Strict SpreadsheetML main namespace.
	NSStrict = "http://purl.oclc.org/ooxml/spreadsheetml/main"
	// NSRel is the Transitional relationships namespace (r:id).
	NSRel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
	// NSRelStrict is the Strict relationships namespace.
	NSRelStrict = "http://purl.oclc.org/ooxml/officeDocument/relationships"
	// NSPackageRel is the namespace of a .rels part.
	NSPackageRel = "http://schemas.openxmlformats.org/package/2006/relationships"
)

// The namespaces of a legacy VML drawing (xl/drawings/vmlDrawingN.vml,
// as Excel writes it: corpus closedxml CommentAndButton.xlsx, apache-poi
// 45544.xlsx): VML shapes (v:), Office extensions (o:) and Excel's
// client data (x:).
const (
	NSVML       = "urn:schemas-microsoft-com:vml"
	NSVMLOffice = "urn:schemas-microsoft-com:office:office"
	NSVMLExcel  = "urn:schemas-microsoft-com:office:excel"
)

// The namespaces of Excel's extensions that carry per-object GUIDs in a
// worksheet (corpus: the xr:uid on worksheet roots, autoFilter,
// dataValidation and hyperlink; xr2:uid on x14:sparklineGroup; the
// x14:cfRule id and the x14:id that names it from the main rule).
const (
	// NSX14 is the Excel 2010 SpreadsheetML extension namespace (x14:).
	NSX14 = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"
	// NSRevision is the Excel revision namespace of xr:uid.
	NSRevision = "http://schemas.microsoft.com/office/spreadsheetml/2014/revision"
	// NSRevision2 is the namespace of xr2:uid.
	NSRevision2 = "http://schemas.microsoft.com/office/spreadsheetml/2015/revision2"
	// NSRevision3 is the namespace of xr3:uid.
	NSRevision3 = "http://schemas.microsoft.com/office/spreadsheetml/2016/revision3"
)

// IsRevision reports whether uri is one of Excel's revision namespaces
// (xr, xr2, xr3), whose uid attributes are per-object GUIDs.
func IsRevision(uri string) bool {
	return uri == NSRevision || uri == NSRevision2 || uri == NSRevision3
}

// IsMain reports whether uri is a SpreadsheetML main namespace
// (Transitional or Strict).
func IsMain(uri string) bool { return uri == NSMain || uri == NSStrict }

// IsRel reports whether uri is a relationships namespace (Transitional or
// Strict), the namespace of r:id.
func IsRel(uri string) bool { return uri == NSRel || uri == NSRelStrict }

// MainChild returns the first element child of n whose name is local in
// a SpreadsheetML main namespace, or nil.
func MainChild(n *tree.Node, local string) *tree.Node {
	for e := range n.ElementsSeq() {
		if e.Local() == local && IsMain(e.Space()) {
			return e
		}
	}
	return nil
}

// IsTrue reports whether a boolean attribute value is true: "1" or
// "true", as Excel writes them. Anything else, absent included, is
// false.
func IsTrue(s string) bool { return s == "1" || s == "true" }

// ParseIndex parses an index or count attribute: an unsigned decimal of
// one to nine digits, no sign, no spaces (so the value fits any int). It
// reports false for anything else.
func ParseIndex(s string) (int, bool) {
	if s == "" || len(s) > 9 {
		return 0, false
	}
	n := 0
	for i := 0; i < len(s); i++ {
		c := s[i]
		if c < '0' || c > '9' {
			return 0, false
		}
		n = n*10 + int(c-'0')
	}
	return n, true
}

// MaxSharedIndex is the largest si of a shared formula, an unsigned
// 32-bit number (CT_CellFormula, ECMA-376 Part 1 §18.3.1.40).
const MaxSharedIndex = math.MaxUint32

// ParseSharedIndex parses the si of a shared formula: an unsigned decimal
// up to MaxSharedIndex, no sign, no spaces. It names a group and counts
// nothing, so its size costs nothing. It reports false for anything else.
func ParseSharedIndex(s string) (int, bool) {
	n, err := strconv.ParseUint(s, 10, 32)
	if err != nil || n > math.MaxInt {
		return 0, false
	}
	return int(n), true
}
