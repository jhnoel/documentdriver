package build

import (
	"errors"
	"strings"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// seedProps are the w:rPr properties the HTML carries, by local name, in
// runPropertiesOf's terms, each with the part of a formatting that is
// its value.
var seedProps = []struct {
	local string
	only  func(f html.Fmt) html.Fmt
}{
	{"rStyle", func(f html.Fmt) html.Fmt { return html.Fmt{CharacterStyle: f.CharacterStyle} }},
	{"b", func(f html.Fmt) html.Fmt { return html.Fmt{Bold: f.Bold, Resets: f.Resets & 1} }},
	{"i", func(f html.Fmt) html.Fmt { return html.Fmt{Italic: f.Italic, Resets: f.Resets & 2} }},
	{"u", func(f html.Fmt) html.Fmt { return html.Fmt{Underline: f.Underline, Resets: f.Resets & 4} }},
	{"strike", func(f html.Fmt) html.Fmt { return html.Fmt{Strike: f.Strike, Resets: f.Resets & 8} }},
	{"vertAlign", func(f html.Fmt) html.Fmt { return html.Fmt{VertAlign: f.VertAlign, Resets: f.Resets & 16} }},
	{"highlight", func(f html.Fmt) html.Fmt { return html.Fmt{Highlight: f.Highlight} }},
	{"color", func(f html.Fmt) html.Fmt { return html.Fmt{Color: f.Color} }},
	{"sz", func(f html.Fmt) html.Fmt { return html.Fmt{FontSize: f.FontSize} }},
	{"rFonts", func(f html.Fmt) html.Fmt { return html.Fmt{FontFamily: f.FontFamily} }},
}

// keptForNewText are the w:rPr properties read does not show that new
// text keeps from the run at its place: fonts (their other scripts'),
// complex-script bold, italic and size, right-to-left direction,
// language and proofing. Nothing
// that hides, moves or restyles text (w:vanish, w:caps, w:position, an
// effect) is among them.
var keptForNewText = map[string]bool{"rFonts": true, "bCs": true, "iCs": true, "szCs": true, "rtl": true, "lang": true, "noProof": true}

// seedShown reports whether property local is one the HTML carries.
func seedShown(local string) bool {
	for _, p := range seedProps {
		if p.local == local {
			return true
		}
	}
	return false
}

// KeptForNewText returns the bytes of what a changed seed (RunSeed.Changed)
// copies of run properties rpr (nil for none) besides the properties the
// HTML carries: the keptForNewText children, in order. Two runs with the
// same such bytes seed new text alike.
func KeptForNewText(rpr *tree.Node) string {
	if rpr == nil {
		return ""
	}
	var b strings.Builder
	for c := range rpr.ElementsSeq() {
		if keptForNewText[c.Local()] && model.IsW(c, c.Local()) {
			b.Write(c.Bytes())
		}
	}
	return b.String()
}

// SameAsShown reports whether formatting f is what the seed's run
// already has: every property f carries equals the run's direct value
// or the value it resolves to (an unset property counts as the direct
// one when the run sets none).
func SameAsShown(f html.Fmt, seed *html.RunSeed) bool {
	for _, p := range seedProps {
		if changedProp(p.only, f, seed) {
			return false
		}
	}
	return true
}

// SameOnParagraph is SameAsShown for a run read shows only through its
// paragraph (a paragraph of line breaks alone): of its formatting read
// shows on the paragraph only the font, colour, size and bold or italic
// switched off (view's inheritable formatting), so only those count.
func SameOnParagraph(f html.Fmt, seed *html.RunSeed) bool {
	onParagraph := func(f html.Fmt) html.Fmt {
		var off uint8
		if f.Resets&1 != 0 && !f.Bold {
			off |= 1
		}
		if f.Resets&2 != 0 && !f.Italic {
			off |= 2
		}
		return html.Fmt{Resets: off, Color: f.Color, FontSize: f.FontSize, FontFamily: f.FontFamily}
	}
	return SameAsShown(onParagraph(f), &html.RunSeed{Direct: onParagraph(seed.Direct), Resolved: onParagraph(seed.Resolved)})
}

// changedProp reports whether the property only selects differs in f
// from both the seed's direct and its resolved formatting.
func changedProp(only func(html.Fmt) html.Fmt, f html.Fmt, seed *html.RunSeed) bool {
	v := only(onResets(f))
	return v != only(onResets(seed.Direct)) && v != only(onResets(seed.Resolved))
}

// onResets returns f without the reset bits of the properties it
// switches on: the HTML input marks a property it names (<b>) as reset
// too, and a reset only means something for a property that is off.
func onResets(f html.Fmt) html.Fmt {
	for _, r := range []struct {
		bit uint8
		on  bool
	}{{1, f.Bold}, {2, f.Italic}, {4, f.Underline}, {8, f.Strike}, {16, f.VertAlign.OK}} {
		if r.on {
			f.Resets &^= r.bit
		}
	}
	return f
}

// seededProperties gives run r (placed, held by the builder's handle)
// the properties of f starting from the seed's run: a copy of its w:rPr
// (recorded as a copy, so it may keep the source's faults), with each
// property f carries that differs from what the run shows set, reset or
// removed (rFonts keeps its other scripts' fonts; a theme font or colour
// that would override the new value goes). A copy left empty goes.
func (b *builder) seededProperties(r *tree.Node, f html.Fmt, seed *html.RunSeed) error {
	h := b.h
	var rpr *tree.Node
	if seed.RPr != nil {
		nodes, err := h.Workspace().Parse(r, seed.RPr.Bytes(), nil)
		if err != nil || len(nodes) != 1 {
			return errors.Join(errors.New("build: copying a replaced run's properties"), err)
		}
		h.Workspace().RecordCopy(nodes[0], seed.RPr)
		if err := h.PlaceNew(r, nodes[0]); err != nil {
			return err
		}
		rpr = nodes[0]
		if seed.Changed {
			if err := dropForNewText(h, rpr); err != nil {
				return err
			}
		}
	}
	for _, p := range seedProps {
		if !changedProp(p.only, f, seed) && !(seed.Changed && p.local == "rStyle" && f.CharacterStyle != seed.Direct.CharacterStyle) {
			continue
		}
		want := runPropertiesOf(p.only(f))
		if len(want) == 0 {
			if err := removeProp(b, rpr, p.local); err != nil {
				return err
			}
			continue
		}
		if rpr == nil {
			var err error
			if rpr, err = h.EnsureIn(r, docxedit.W("rPr")); err != nil {
				return err
			}
		}
		c, err := h.EnsureIn(rpr, docxedit.W(p.local))
		if err != nil {
			return err
		}
		// What the new value overrides: a toggle's off value, a theme
		// font or colour that wins over the one written.
		var drop []string
		switch p.local {
		case "b", "i", "strike":
			drop = []string{"val"}
		case "rFonts":
			drop = []string{"asciiTheme", "hAnsiTheme"}
		case "color":
			drop = []string{"themeColor", "themeTint", "themeShade"}
		}
		for _, d := range drop {
			if _, ok := model.Attr(c, d); ok {
				if err := h.RemoveNodeAttr(c, wq(c, d)); err != nil {
					return err
				}
			}
		}
		for _, a := range want[0].attrs {
			v := a[1]
			if p.local == "sz" {
				if v, err = fontSize(c, f.FontSize.V); err != nil {
					return err
				}
			}
			if err := h.SetNodeAttr(c, wq(c, a[0]), v); err != nil {
				return err
			}
		}
	}
	if rpr != nil && rpr.FirstElement() == nil {
		return h.RemoveNode(rpr)
	}
	return nil
}

// ChangedDiffers reports whether a changed seed of seed's run
// (RunSeed.Changed) would give new text other properties than seed
// itself: its w:rPr has a property dropForNewText removes, or a
// character style read does not show.
func ChangedDiffers(seed *html.RunSeed) bool {
	if seed.RPr == nil {
		return false
	}
	if seed.Direct.CharacterStyle != seed.Resolved.CharacterStyle {
		return true
	}
	for c := range seed.RPr.ElementsSeq() {
		if !model.IsW(c, c.Local()) || !seedShown(c.Local()) && !keptForNewText[c.Local()] {
			return true
		}
	}
	return false
}

// dropForNewText removes from rpr, a copy for new text, every property
// that is neither one the HTML carries nor one new text keeps
// (keptForNewText).
func dropForNewText(h *core.Handle, rpr *tree.Node) error {
	for _, c := range rpr.Elements() {
		if model.IsW(c, c.Local()) && (seedShown(c.Local()) || keptForNewText[c.Local()]) {
			continue
		}
		if err := h.RemoveNode(c); err != nil {
			return err
		}
	}
	return nil
}

// removeProp removes property local from rpr (nil: there is none): the
// element, or for rFonts its ascii and hAnsi fonts (and their themes),
// the element only when no font is left.
func removeProp(b *builder, rpr *tree.Node, local string) error {
	if rpr == nil {
		return nil
	}
	c := model.ChildW(rpr, local)
	if c == nil {
		return nil
	}
	if local == "rFonts" {
		for _, a := range []string{"ascii", "hAnsi", "asciiTheme", "hAnsiTheme"} {
			if _, ok := model.Attr(c, a); ok {
				if err := b.h.RemoveNodeAttr(c, wq(c, a)); err != nil {
					return err
				}
			}
		}
		if len(c.Attrs()) > 0 {
			return nil
		}
	}
	return b.h.RemoveNode(c)
}
