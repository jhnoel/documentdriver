package build

import (
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
)

// AddStyle places a custom paragraph style, sharing the paragraph and
// run property writers with HTML input. The style has no implicit base.
func AddStyle(h *core.Handle, id, css string) error {
	f, err := html.StyleFormat(css)
	if err != nil {
		return err
	}
	root := h.Elem(0)
	nodes, err := h.Workspace().Parse(root, []byte(`<w:style w:type="paragraph" w:customStyle="1"/>`), nsW)
	if err != nil {
		return err
	}
	s := nodes[0]
	if err := h.PlaceAt(root, s, nil); err != nil {
		return err
	}
	if err := h.SetNodeAttr(s, wq(s, "styleId"), id); err != nil {
		return err
	}
	name, err := h.EnsureIn(s, docxedit.W("name"))
	if err != nil {
		return err
	}
	if err := h.SetNodeAttr(name, wq(name, "val"), id); err != nil {
		return err
	}
	if err := Properties(h, s, html.ParaAttrs{Tag: "p", CSS: html.Some(css)}); err != nil {
		return err
	}
	return runProperties(h, s, f)
}
