package model

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

// IsRunContent reports whether n is content the schema allows only
// inside a run (w:r): text (KindText), a character leaf (KindChar), or an
// object (KindObject) other than an equation, which may stand in a
// paragraph of its own.
func IsRunContent(n *tree.Node) bool {
	switch Classify(n) {
	case KindText, KindChar:
		return true
	case KindObject:
		return !IsLocal(n, "oMath") && !IsLocal(n, "oMathPara")
	}
	return false
}

// HasContentOutsideRun reports whether paragraph p holds run content
// (IsRunContent) outside any run: directly under w:p, or under a wrapper
// that is not a run (a hyperlink, a revision, a field, a content
// control; of an mc:AlternateContent its effective branch). The file is
// defective there (CT_P allows none); read does not show such content and
// find does not count it (ruling B76 (d), contract §10). Nested
// paragraphs are not p's content.
func HasContentOutsideRun(p *tree.Node) bool {
	found := false
	p.Walk(func(n *tree.Node) bool {
		switch {
		case found:
			return false
		case n == p:
			return true
		case !IsElement(n), IsW(n, "p"), IsW(n, "r"), Classify(n) == KindProps,
			IsLocal(n, "oMath"), IsLocal(n, "oMathPara"):
			return false
		case IsRunContent(n):
			found = true
			return false
		case IsLocal(n, "Choice"):
			// Of an mc:AlternateContent only the effective branch
			// (AlternateContentBranch) is content.
			return false
		}
		return true
	})
	return found
}
