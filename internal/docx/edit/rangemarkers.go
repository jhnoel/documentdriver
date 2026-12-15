package edit

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// revisionRangeMarkers are the local names of the WordprocessingML
// revision range markers (ruling B56): w:moveFromRangeStart/End,
// w:moveToRangeStart/End and the w:customXml…RangeStart/End pairs. Their
// w:id is in the revision id space for the floor new revision ids are
// numbered above. The list is read from the generated wml schema table
// (revisionRangeMarkerNames), never written by hand.
var revisionRangeMarkers = revisionRangeMarkerNames()

// revisionRangeMarkerNames returns the revision range markers of the
// schema's range markup (EG_RangeMarkupElements, which the generated
// table flattens into every block container; w:CT_Body is read): each
// child X…Start whose partner X…End is a child too and whose complex type
// requires a w:author, as a tracked change does (w:CT_TrackChange,
// w:CT_MoveBookmark); the Start and its End are both markers. Bookmarks,
// comment ranges and permission ranges carry no author and are left out.
func revisionRangeMarkerNames() map[string]bool {
	m, _ := schema.ContentModel("w:CT_Body")
	children := map[string]bool{}
	for _, c := range m.Children {
		if c.Prefix == "w" {
			children[c.Local] = true
		}
	}
	out := map[string]bool{}
	for _, c := range m.Children {
		stem, ok := strings.CutSuffix(c.Local, "Start")
		if c.Prefix != "w" || !ok || !children[stem+"End"] || !requiresAuthor(c.Type) {
			continue
		}
		out[c.Local], out[stem+"End"] = true, true
	}
	return out
}

// requiresAuthor reports whether the WordprocessingML complex type ctype
// has a required w:author attribute.
func requiresAuthor(ctype string) bool {
	m, ok := schema.ContentModel(ctype)
	if !ok {
		return false
	}
	for _, a := range m.Attrs {
		if a.Prefix == "w" && a.Local == "author" && a.Required {
			return true
		}
	}
	return false
}

// isRevisionRangeMarker reports whether n is a revision range marker
// element (revisionRangeMarkers, as model.IsW: by local name in no
// namespace or WordprocessingML).
func isRevisionRangeMarker(n *tree.Node) bool {
	return model.IsElement(n) && revisionRangeMarkers[n.Local()] && model.IsW(n, n.Local())
}
