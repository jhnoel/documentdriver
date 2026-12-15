package edit

import "fmt"

// ShapeIDsExhausted is a page that has no free shape ID for an op's
// new shapes (operation_failed, a limit of the document, not a tool
// fault): new IDs are the page's highest plus one onward, and a shape
// ID is an unsigned 32-bit number, so a page whose highest ID is
// 4294967295 has none, and one whose highest is near it has fewer
// than a copy of several shapes needs.
type ShapeIDsExhausted struct {
	// Page is the page's address ("page2").
	Page string
	// Highest is the page's highest shape ID, nested shapes included.
	Highest uint32
	// Need is how many new IDs the op needs (1, or the shapes of a copy).
	Need int
}

// Error implements error.
func (e *ShapeIDsExhausted) Error() string { return "vsdx edit: " + e.Reason() }

// Reason returns the refusal's message: the page, its highest ID, and
// why no new ID follows it.
func (e *ShapeIDsExhausted) Reason() string {
	if e.Need > 1 && e.Highest < ^uint32(0) {
		return fmt.Sprintf("%s has no free shape ID for %d new shapes: its highest shape ID is %d, and new IDs are the highest plus one onward, up to %d", e.Page, e.Need, e.Highest, ^uint32(0))
	}
	return fmt.Sprintf("%s has no free shape ID: its highest shape ID is %d, the largest a shape ID can be, and new IDs are the highest plus one", e.Page, e.Highest)
}
