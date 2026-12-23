package edit

import "strings"

// UnreadablePartError is a part an edit needs that parses but is not
// what its relationship says (a notes part without its w:footnotes or
// w:endnotes root, a relationship to a part the package lacks): the operation's target is unreadable (contract
// section 10). Explain says so in words for the contract's errors.
type UnreadablePartError struct {
	// Part is the part name, with its leading slash.
	Part string
	// Why says what is wrong with it.
	Why string
}

// Error returns the error with the package prefix.
func (e *UnreadablePartError) Error() string { return "edit: " + e.Part + " " + e.Why }

// Explain names the part as read shows parts and says what is wrong.
func (e *UnreadablePartError) Explain() string {
	return strings.TrimPrefix(e.Part, "/") + " " + e.Why
}
