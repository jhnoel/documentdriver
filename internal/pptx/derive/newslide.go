package derive

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

// What PowerPoint writes for a slide it makes from a layout (Home > New
// Slide) is derived from the PowerPoint-authored slides of the corpus
// that are still as made: every object a placeholder with an empty
// p:spPr and no run of text (72 slides of 52 decks; for example
// apache-poi/test-data/slideshow/60042.pptx slide2 from its "Title and
// Content" layout, and apache-tika's testPPT_oleWorkbook.pptx slide1,
// PowerPoint 16, from its "Title Slide" layout):
//
//   - the layout's placeholders, in its order, ids 2, 3, ... and each
//     named as the layout's with the number after it replaced by id - 1
//     ("Picture Placeholder 8" becomes "Picture Placeholder 3", id 4, in
//     libreoffice-core sd/qa/unit/data/pptx/tdf146223.pptx);
//   - p:ph with the layout's type, orient, sz and idx (orient="vert"
//     in libreoffice-core's tdf169825_vertical_layouts.pptx), without
//     hasCustomPrompt (tdf163239.pptx, picture-placeholder-custom-prompt.pptx);
//   - p:cNvSpPr with a:spLocks noGrp="1", an empty p:spPr, and a text
//     body of one empty paragraph except on picture, media, table,
//     chart, SmartArt and clip art placeholders (python-pptx's
//     ph-unpopulated-placeholders.pptx), which have none;
//   - no date, footer or slide number placeholder. Of the 1,850 slides
//     of the 1,029 PowerPoint decks whose masters have no p:hf (header
//     and footer not applied to all slides), 22 have one. A deck whose
//     master's p:hf leaves them on shows them on some of its slides
//     (slide numbers on 180 of 273), which slide.add does not follow:
//     the slide gets none (an open question in docs/design.md).

// NewSlidePlaceholders returns the placeholders of the layout (a
// p:sldLayout root) that a slide made from it gets, in order: the p:sp
// children of its shape tree with a p:ph, except the date, footer,
// slide number and header placeholders (dt, ftr, sldNum, hdr).
func NewSlidePlaceholders(layout *tree.Node) []*tree.Node {
	tr := Path(layout, PML, "cSld", "spTree")
	if tr == nil {
		return nil
	}
	var out []*tree.Node
	for sp := range tr.ElementsSeq() {
		if !Is(sp, PML, "sp") {
			continue
		}
		ph := Path(sp, PML, "nvSpPr", "nvPr", "ph")
		if ph == nil {
			continue
		}
		switch t, _ := ph.Attr("type"); t {
		case "dt", "ftr", "sldNum", "hdr":
			continue
		}
		out = append(out, sp)
	}
	return out
}

// PlaceholderHasText reports whether a new slide's placeholder of type
// t (as p:ph writes it, "" for none) gets a text body: every type but
// picture, media, table, chart, SmartArt and clip art.
func PlaceholderHasText(t string) bool {
	switch t {
	case "pic", "media", "tbl", "chart", "dgm", "clipArt":
		return false
	}
	return true
}

// ListRIDs returns the relationship ids (r:id) of the p:<item>
// children of root's p:<list> child, in order: the masters of a
// presentation (sldMasterIdLst, sldMasterId) or the layouts of a master
// (sldLayoutIdLst, sldLayoutId). An entry without one is skipped.
func ListRIDs(root *tree.Node, list, item string) []string {
	lst := Child(root, PML, list)
	if lst == nil {
		return nil
	}
	var out []string
	for e := range lst.ElementsSeq() {
		if !Is(e, PML, item) {
			continue
		}
		if rid, ok := AttrNS(e, REL, "id"); ok {
			out = append(out, rid)
		}
	}
	return out
}
