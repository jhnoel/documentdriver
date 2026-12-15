package view

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// BodyBlocks returns the top-level blocks of d's body as a render lays
// them out, in order: its paragraphs and tables, looking through content
// controls, custom XML and the effective branch of alternate content
// (effectiveStoryChildren), section by section. RenderAgentBlocks takes a
// set of them.
func BodyBlocks(d *model.Document) []*tree.Node {
	b := d.XML.Body()
	if b == nil {
		return nil
	}
	return effectiveBlockChildren(b)
}

// RenderAgentBlocks is RenderAgent in the markup view that emits only the
// top-level body blocks in keep (BodyBlocks), a list holding one of them
// whole (widenToLists), and no header, footer or note body. The rest of
// the document is laid out, never rendered: what runs across it (list
// membership and labels, table numbers, revision numbers, note labels,
// paragraph addresses) is counted as a full render counts it, so every
// block emitted is byte for byte RenderAgent's. A block it skips is not
// in Blocks or Regions. The header, footer and note paragraph addresses,
// which only those stories use, are not looked up.
func RenderAgentBlocks(d *model.Document, opt Options, keep map[*tree.Node]bool) (*Rendered, error) {
	r := newRenderer(d, d.XML, Markup, opt, nil, true)
	r.story = map[*tree.Node]model.ParaID{} // no header, footer or note is rendered
	blocks := blockFilter(keep)
	if blocks == nil {
		blocks = blockFilter{}
	}
	out := r.renderParts(d.ParaIDs().IDs, &renderFilter{blocks: blocks, chrome: map[string]bool{}})
	if r.err != nil {
		return nil, r.err
	}
	return out, nil
}

// RevisionIDsRepeat reports whether two revision-like elements of d's
// main document, the headers and footers its sections use or its notes
// carry the same w:id (idsRepeat): when it is false, the markup shows
// every revision under its stored id (RevisionNumbers is nil), so a
// revision's markup depends on nothing outside its own element.
func RevisionIDsRepeat(d *model.Document) bool {
	parts := append([]*model.XML{d.XML}, partsOf(d.Pkg.Part, ChromePartNames(d.Pkg, d.XML))...)
	return idsRepeat(append(parts, partsOf(d.Pkg.Part, []string{footnotesPart, endnotesPart})...))
}
