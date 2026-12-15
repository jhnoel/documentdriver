package sml

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

// NSMC is the markup compatibility namespace (mc:AlternateContent,
// ECMA-376 Part 3), the same in Transitional and Strict packages.
const NSMC = "http://schemas.openxmlformats.org/markup-compatibility/2006"

// Entries returns the entries of the list element c whose entries are
// main-namespace elements named member (cellXfs and xf, fonts and
// font), in index order: the index a cell's s or an xf's fontId names
// is a position in this list. A member child is one entry. An
// mc:AlternateContent child stands for the members of the branch a
// consumer takes: this tool understands no Choice's Requires, so it
// takes the Fallback (ECMA-376 Part 3 §10.2.1), as Excel does for a
// vendor namespace (a Hancell writer wraps xfs, fonts and borders in
// AlternateContent with an hs: Choice: apache-poi
// style-alternate-content.xlsx). Its entries are the Fallback's
// members. Other children (other namespaces) are not entries.
//
// The positions after an AlternateContent are known only when every
// branch holds the same number of members (a missing Fallback holds
// none) and none nests another AlternateContent: then every consumer
// counts the same entries, whichever branch it takes. When one does not,
// ok is false and the entries after it are not derived; out holds the
// entries before it.
func Entries(c *tree.Node, member string) (out []*tree.Node, ok bool) {
	for e := range c.ElementsSeq() {
		switch {
		case IsMain(e.Space()) && e.Local() == member:
			out = append(out, e)
		case e.Space() == NSMC && e.Local() == "AlternateContent":
			fallback, same := alternateEntries(e, member)
			if !same {
				return out, false
			}
			out = append(out, fallback...)
		}
	}
	return out, true
}

// alternateEntries returns the members of an mc:AlternateContent's
// Fallback, and whether every branch (each Choice and the Fallback, an
// absent Fallback counting as empty) holds as many members and none
// holds a nested AlternateContent.
func alternateEntries(ac *tree.Node, member string) ([]*tree.Node, bool) {
	var fallback []*tree.Node
	counts := []int{}
	hasFallback := false
	for b := range ac.ElementsSeq() {
		if b.Space() != NSMC || b.Local() != "Choice" && b.Local() != "Fallback" {
			continue
		}
		var members []*tree.Node
		for e := range b.ElementsSeq() {
			if e.Space() == NSMC && e.Local() == "AlternateContent" {
				return nil, false
			}
			if IsMain(e.Space()) && e.Local() == member {
				members = append(members, e)
			}
		}
		counts = append(counts, len(members))
		if b.Local() == "Fallback" && !hasFallback {
			fallback, hasFallback = members, true
		}
	}
	for _, n := range counts {
		if n != len(fallback) {
			return nil, false
		}
	}
	return fallback, true
}
