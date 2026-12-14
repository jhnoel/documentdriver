package derive

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

// PlaceholdersOf returns the shapes (p:sp) directly in a shape tree whose
// placeholder type, as written, is typ: the notes text of a notes slide
// or notes master is its "body" placeholder, the slide picture its
// "sldImg". Shapes inside groups or mc:AlternateContent are not
// placeholders PowerPoint shows as the notes, so they are not listed.
func PlaceholdersOf(spTree *tree.Node, typ string) []*tree.Node {
	if spTree == nil {
		return nil
	}
	var out []*tree.Node
	for e := range spTree.ElementsSeq() {
		if !Is(e, PML, "sp") {
			continue
		}
		if ph, ok := ReadPh(e); ok && ph.Type == typ {
			out = append(out, e)
		}
	}
	return out
}
