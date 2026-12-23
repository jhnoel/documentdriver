package view

import (
	"errors"
	"slices"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// renderSettled renders the final or original view as accept-all or
// reject-all actually leaves the document (surface.rs render_settled): a
// private copy of the main document and of its headers and footers is
// settled and rendered. Its paragraphs carry the source's addresses and
// story positions, and the returned regions and blocks name the source's
// paragraphs. It reports false when the copy cannot be settled; the caller
// then renders the view from the unsettled document.
func renderSettled(d *model.Document, v View, opt Options, agent bool) (*Rendered, bool, error) {
	sm, ok, err := settleMain(d, v)
	if !ok || err != nil {
		return nil, false, err
	}
	cp, orig := sm.cp, sm.orig
	accept := v == Final
	source := d.ParaIDs().IDs
	overlay := map[string]*model.XML{}
	for _, part := range ChromePartNames(d.Pkg, cp) {
		px, ok := d.Pkg.ParsePart(part)
		if !ok {
			continue
		}
		if _, err := revise.Settle(core.Private(docxedit.Format, px.Root()), revise.Scope(px), revise.Options{Accept: accept, DropEmptiedLinks: true}); err != nil {
			if errors.Is(err, revise.ErrSettle) {
				return nil, false, nil
			}
			return nil, false, err
		}
		overlay[part] = px
	}
	ids := map[*tree.Node]model.ParaID{}
	for _, c := range cp.AllParagraphs() {
		if o, ok := orig[c]; ok {
			ids[c] = source[o]
		}
	}
	r := newRenderer(d, cp, v, opt, overlay, agent)
	out := r.renderParts(ids, nil)
	if r.err != nil {
		return nil, false, r.err
	}
	remap := func(nodes []*tree.Node) []*tree.Node {
		var mapped []*tree.Node
		for _, n := range nodes {
			if o, ok := orig[n]; ok {
				mapped = append(mapped, o)
			}
		}
		return mapped
	}
	for i := range out.Regions {
		if g := out.Regions[i]; g.Kind == RegionBody || g.Kind == RegionBox && g.Part == d.Pkg.DocumentPartName() {
			out.Regions[i].Paragraphs = remap(out.Regions[i].Paragraphs)
		}
	}
	for i := range out.Blocks {
		out.Blocks[i].Paragraphs = remap(out.Blocks[i].Paragraphs)
	}
	return out, true, nil
}

// settledMain is a settled copy of the main document (settleMain).
type settledMain struct {
	// cp is the settled copy read renders the view from.
	cp *model.XML
	// orig maps each paragraph of the copy that has an address to the
	// source paragraph whose address read shows for it.
	orig map[*tree.Node]*tree.Node
	// parts maps each paragraph of the copy to the source paragraphs
	// whose content it holds, in order: its own alone, unless settling
	// joined others into it (a paragraph mark the view removes).
	parts map[*tree.Node][]*tree.Node
}

// settleMain settles a private copy of the main document for view v
// (Final accepts every revision, Original rejects them), recording for
// each paragraph of the copy the source paragraph whose address read
// shows for it and the source paragraphs whose content it holds. It
// reports false, with no error, when no copy can be settled; read then
// renders the view from the unsettled document.
func settleMain(d *model.Document, v View) (settledMain, bool, error) {
	b, err := d.Pkg.DocumentXML()
	if err != nil {
		return settledMain{}, false, nil //nolint:nilerr // no copy: the caller renders unsettled, as docxdriver does
	}
	cp, err := model.ParseXML(b)
	if err != nil {
		return settledMain{}, false, nil //nolint:nilerr // as above
	}
	originals, copies := d.XML.AllParagraphs(), cp.AllParagraphs()
	if len(originals) != len(copies) {
		return settledMain{}, false, nil
	}
	source := d.ParaIDs().IDs
	sm := settledMain{cp: cp, orig: make(map[*tree.Node]*tree.Node, len(copies)), parts: make(map[*tree.Node][]*tree.Node, len(copies))}
	for i, c := range copies {
		sm.parts[c] = []*tree.Node{originals[i]}
		if _, ok := source[originals[i]]; ok {
			sm.orig[c] = originals[i]
		}
	}
	moved := func(from, to *tree.Node) {
		if o, ok := sm.orig[from]; ok {
			sm.orig[to] = o
		}
	}
	join := func(_ *core.Handle, survivor, absorbed *tree.Node) error {
		sm.parts[survivor] = append(slices.Clone(sm.parts[absorbed]), sm.parts[survivor]...)
		return nil
	}
	if _, err := revise.Settle(core.Private(docxedit.Format, cp.Root()), revise.Scope(cp), revise.Options{Accept: v == Final, Join: join, Moved: moved, DropEmptiedLinks: true}); err != nil {
		if errors.Is(err, revise.ErrSettle) {
			return settledMain{}, false, nil
		}
		return settledMain{}, false, err
	}
	return sm, true, nil
}
