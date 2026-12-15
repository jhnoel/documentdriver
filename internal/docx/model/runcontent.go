package model

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

// Shown is what read shows for one element of a paragraph's content: the
// one decision read's renderer (internal/docx/view), the paragraph text
// (ParagraphText), the segment offsets select resolves through
// (BuildSegments), comment anchors and bookmark text all take (ruling
// B89).
type Shown uint8

// The answers of ShownAs.
const (
	// ShownNot is nothing to show: a property, a marker, a nested story
	// paragraph, a character data node.
	ShownNot Shown = iota
	// ShownStray is content standing where the schema does not allow it
	// (run content outside a run, or a wrapper or equation inside one):
	// not shown, not part of the text, never edited; a selection that
	// would span it is refused (B76 (d), B89).
	ShownStray
	// ShownText is a w:t: its character data.
	ShownText
	// ShownDeleted is a w:delText: its character data, in the views that
	// show deletions.
	ShownDeleted
	// ShownChar is a one-character leaf (KindChar): its character.
	ShownChar
	// ShownObject is one object, ObjectChar in the text: an equation at
	// paragraph level; in a run a drawing, a picture, an embedded object,
	// an mc:AlternateContent (whatever its branches hold), a note
	// reference or another KindObject leaf, or an element of a vocabulary
	// the taxonomy does not name.
	ShownObject
	// ShownRun is a w:r: its children are run content (ShownAs with inRun).
	ShownRun
	// ShownContent is a wrapper whose children are paragraph content
	// (a hyperlink, a revision, a field, a content control, a ruby, an
	// unknown element at paragraph level).
	ShownContent
	// ShownBranch is an mc:AlternateContent at paragraph level: its
	// effective branch (AlternateContentBranch) is paragraph content.
	ShownBranch
)

// ShownAs returns what read shows for n, a child of paragraph content
// (inRun false: of a w:p or of a ShownContent wrapper) or of a run (inRun
// true).
func ShownAs(n *tree.Node, inRun bool) Shown {
	if !IsElement(n) || IsW(n, "p") {
		return ShownNot
	}
	equation := IsLocal(n, "oMath") || IsLocal(n, "oMathPara")
	if !inRun {
		switch {
		case IsW(n, "r"):
			return ShownRun
		case equation:
			return ShownObject
		case IsLocal(n, "AlternateContent"):
			return ShownBranch
		}
		switch Classify(n) {
		case KindText, KindChar, KindObject:
			return ShownStray
		case KindProps, KindMarker, KindStory:
			return ShownNot
		}
		return ShownContent
	}
	switch {
	case IsW(n, "ruby"):
		return ShownContent
	case IsLocal(n, "AlternateContent"):
		return ShownObject
	case equation:
		return ShownStray
	}
	switch Classify(n) {
	case KindText:
		if IsW(n, "delText") {
			return ShownDeleted
		}
		return ShownText
	case KindChar:
		return ShownChar
	case KindObject, KindUnknown:
		return ShownObject
	case KindWrapper:
		return ShownStray
	}
	return ShownNot
}

// Text returns the text element n, which ShownAs answered s for,
// contributes: a ShownText or ShownDeleted element its character data, a
// ShownChar element its character, a ShownObject element ObjectChar, and
// anything else nothing.
func (s Shown) Text(n *tree.Node) string {
	switch s {
	case ShownText, ShownDeleted:
		return TextContent(n)
	case ShownChar:
		return charText[n.Local()]
	case ShownObject:
		return ObjectChar
	}
	return ""
}

// InView reports whether the text of an element ShownAs answered s for
// shows in view v, inIns and inDel saying whether it is inside an
// insertion or a deletion: the final view shows neither deleted text nor
// content of a deletion, the original nothing of an insertion, the all
// view everything.
func (s Shown) InView(v View, inIns, inDel bool) bool {
	switch v {
	case Current:
		return s != ShownDeleted && !inDel
	case Baseline:
		return !inIns
	}
	return true
}

// HasContentOutsideRun reports whether paragraph p holds run content
// outside any run (ShownAs gives ShownStray at paragraph level): directly
// under w:p, or under a wrapper that is not a run (a hyperlink, a
// revision, a field, a content control; of an mc:AlternateContent its
// effective branch). The file is defective there (CT_P and those
// wrappers allow runs, not run content); read does not show it, notes it,
// and no text counts it (B76 (d), B89). Nested paragraphs are not p's
// content.
func HasContentOutsideRun(p *tree.Node) bool {
	var walk func(n *tree.Node) bool
	walk = func(n *tree.Node) bool {
		for c := range n.ChildrenSeq() {
			switch ShownAs(c, false) {
			case ShownStray:
				return true
			case ShownContent:
				if walk(c) {
					return true
				}
			case ShownBranch:
				if b := AlternateContentBranch(c); b != nil && walk(b) {
					return true
				}
			}
		}
		return false
	}
	return walk(p)
}
