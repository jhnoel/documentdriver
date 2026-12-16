package model

import (
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/place"
	"github.com/jhnoel/documentdriver/internal/vsdx/text"
)

// fillObject derives one object's values: geometry (box, ends, sites,
// the geom form and path),
// paint (fill, line), text (html, plain text), the text block,
// shape data and hyperlinks, each
// omitted with a reason when it cannot be derived. form is scratch for
// the text formats, reused across a page's shapes (nil for a fresh one).
func fillObject(o *Object, r *inherit.Resolver, s *inherit.Shape, f place.Frame, pageH float64, opt Options, form *text.Formats) {
	geometry(o, r, s, f, pageH, opt)
	pathOf(o, r, s, f, pageH)
	paint(o, r, s)
	if form == nil {
		form = &text.Formats{}
	}
	textOfInto(o, r, s, form)
	textBlockInfoOf(o, r, s, f, pageH, opt.Draw || opt.Full)
	if opt.Draw {
		drawingOf(o, r, s, f, pageH)
	}
	var propsOmitted []Omission
	o.Props, propsOmitted = readProps(o.ID, r, s)
	o.Omitted = append(o.Omitted, propsOmitted...)
	hyperlinksOf(o, r, s)
}
