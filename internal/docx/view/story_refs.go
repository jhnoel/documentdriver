package view

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Story is what read shows of a header or footer part (ReadStory).
type Story struct {
	// HTML is the markup read shows inside the part's <header> or
	// <footer> element, its images' src the aliases read gives them
	// (model.Assets), "" when Blank.
	HTML string
	// Blank: read shows the story as an empty element.
	Blank bool
	// Refs are the addresses the markup gives the part's equations and
	// placeholders, keyed by their story-wide addresses: "equation:N" or
	// "opaque:N", N counted across every paragraph of the part in
	// document order (storyRef, the paragraphs of text boxes included).
	// A paragraph read addresses (a stored w14:paraId, storyParaIDs)
	// gives "<id>/equation:N" or "<id>/opaque:N"; the others keep the
	// story-wide address. One read does not show (in a text box's
	// paragraph, inside a drawing read shows as one placeholder) has no
	// entry.
	Refs map[string]string
}

// ReadStory renders story part, a header or footer part of d, as read
// renders it (the markup view in agent form, renderChromeInner) and
// returns what that render wrote, its images named as read names them
// (AliasSources), so header.set and footer.set take back exactly what
// read sends. A part that is absent or does not parse
// is a blank story.
func ReadStory(d *model.Document, part string, opt Options) (Story, error) {
	r := newRenderer(d, d.XML, Markup, opt, nil, true)
	r.story = r.storyParaIDs(d.ParaIDs().IDs)
	r.shown = map[string]string{}
	html, _, blank, sink := r.renderChromeInner(part)
	if r.err != nil {
		return Story{}, r.err
	}
	if sink != nil && len(sink.sources) > 0 {
		html = AliasSources(html, model.AssetAliases(d.Pkg))
	}
	return Story{HTML: html, Blank: blank, Refs: r.shown}, nil
}

// shownRef records, when the render collects them (ReadStory), that
// the markup gives equation or placeholder key n the address ref.
func (c *partCtx) shownRef(n *tree.Node, ref string) {
	if c.r.shown == nil {
		return
	}
	if wide, ok := c.storyRef(n); ok {
		c.r.shown[wide] = ref
	}
}
