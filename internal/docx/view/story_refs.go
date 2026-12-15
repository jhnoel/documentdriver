package view

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// StoryRefs returns the addresses read's markup (the markup view, as
// RenderAgent renders a header or footer) gives the equations and
// placeholders of story part, a header or footer part of d, each keyed
// by its story-wide address: "equation:N" or "opaque:N", N counted
// across every paragraph of the part in document order (storyRef, the
// paragraphs of text boxes included). A paragraph read addresses (a
// stored w14:paraId, storyParaIDs) gives "<id>/equation:N" or
// "<id>/opaque:N"; the others keep the story-wide address. One read
// does not show (in a text box's paragraph, inside a drawing read
// shows as one placeholder) has no entry. The map is what the render
// itself wrote (renderChromeInner, as read renders the part), so
// header.set and footer.set accept exactly what read sends; it is
// empty for a part that is absent or does not parse.
func StoryRefs(d *model.Document, part string, opt Options) (map[string]string, error) {
	r := newRenderer(d, d.XML, Markup, opt, nil, true)
	r.story = r.storyParaIDs(d.ParaIDs().IDs)
	r.shown = map[string]string{}
	r.renderChromeInner(part)
	if r.err != nil {
		return nil, r.err
	}
	return r.shown, nil
}

// shownRef records, when the render collects them (StoryRefs), that
// the markup gives equation or placeholder key n the address ref.
func (c *partCtx) shownRef(n *tree.Node, ref string) {
	if c.r.shown == nil {
		return
	}
	if wide, ok := c.storyRef(n); ok {
		c.r.shown[wide] = ref
	}
}
