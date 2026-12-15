package view

import (
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// runProps is a run's w:rPr cascade as typed values: what the style
// chains and direct properties set, the last setter winning, before it is
// resolved to the formatting the projection renders (fmtState). It holds
// what collectRunCSS writes as CSS for the style catalog.
type runProps struct {
	highlight                  string // a palette name, "" for unset
	weightSet, weightNormal    bool
	styleSet, styleNormal      bool
	decoSet, underline, strike bool
	vertSet                    bool
	vert                       vertAlign
	colorSet                   bool
	color                      string // six hex digits
	sizeSet                    bool
	size                       uint32 // twips (model.HpsMeasure)
	fontSet                    bool
	font                       string // as written, valid by parseFontFamily
}

// collectRunProps adds the properties of the w:rPr p to r, as
// collectRunCSS does to its CSS map. A property whose value read cannot
// show (model.BadRunValue) is left out, so r keeps what it inherits.
func collectRunProps(p *tree.Node, r *runProps) {
	for n := range p.ChildrenSeq() {
		if model.BadRunValue(n) != "" {
			continue
		}
		name := localName(n)
		val := model.AttrOr(n, "val")
		switch name {
		case "highlight":
			if isHighlight(val) {
				r.highlight = val
			}
		case "b":
			r.weightSet, r.weightNormal = true, offValues[val]
		case "i":
			r.styleSet, r.styleNormal = true, offValues[val]
		case "u", "strike":
			on := val != "0" && val != "none" && val != "false" && val != "off"
			r.decoSet = true
			if name == "u" {
				r.underline = on
			} else {
				r.strike = on
			}
		case "vertAlign":
			r.vertSet = true
			switch val {
			case "superscript":
				r.vert = superscript
			case "subscript":
				r.vert = subscript
			default:
				r.vert = baseline
			}
		case "color":
			if len(val) == 6 && allHex(val) {
				r.colorSet, r.color = true, val
			}
		case "sz":
			if v, ok := sizeTwips(val); ok {
				r.sizeSet, r.size = true, v
			}
		case "rFonts":
			if v, ok := model.RunFont(n); ok {
				r.fontSet, r.font = true, v
			}
		}
	}
}

// clearSetBy unsets in r every property c sets.
func (r *runProps) clearSetBy(c runProps) {
	if c.highlight != "" {
		r.highlight = ""
	}
	if c.weightSet {
		r.weightSet, r.weightNormal = false, false
	}
	if c.styleSet {
		r.styleSet, r.styleNormal = false, false
	}
	if c.decoSet {
		r.decoSet, r.underline, r.strike = false, false, false
	}
	if c.vertSet {
		r.vertSet, r.vert = false, baseline
	}
	if c.colorSet {
		r.colorSet, r.color = false, ""
	}
	if c.sizeSet {
		r.sizeSet, r.size = false, 0
	}
	if c.fontSet {
		r.fontSet, r.font = false, ""
	}
}

// cssValue is what declarations makes of a declaration's value v: the
// trimmed value, whether it is kept ("unset" is dropped) and whether it
// is unsafe, which fails the whole declaration list.
func cssValue(v string) (value string, keep, unsafe bool) {
	v = rustTrim(v)
	if v == "" || strings.ContainsFunc(v, func(r rune) bool {
		return isControl(r) || r == '<' || r == '>' || r == '{' || r == '}'
	}) || strings.Contains(ascii.Lower(v), "url(") || strings.Contains(v, "!") {
		return "", false, true
	}
	return v, !strings.EqualFold(v, "unset"), false
}

// format resolves the cascade to the formatting the projection renders.
// Every value in r is one the projection can show (collectRunProps
// leaves the others out), so each property is carried on its own.
func (r *runProps) format() fmtState {
	var f fmtState
	f.highlight = r.highlight
	if r.weightSet {
		f.resets |= resetBold
		f.bold = !r.weightNormal
	}
	if r.styleSet {
		f.resets |= resetItalic
		f.italic = !r.styleNormal
	}
	if r.decoSet {
		f.resets |= resetUnderline | resetStrike
		f.underline, f.strike = r.underline, r.strike
	}
	if r.vertSet {
		f.resets |= resetBaseline
		f.vert = r.vert
	}
	if r.colorSet {
		if v, err := strconv.ParseUint(r.color, 16, 32); err == nil {
			f.color, f.hasColor = uint32(v), true
		}
	}
	if r.sizeSet {
		f.size, f.hasSize = r.size, true
	}
	if r.fontSet {
		if v, keep, unsafe := cssValue(r.font); keep && !unsafe {
			if font, ok := parseFontFamily(v); ok {
				f.font, f.hasFont = font, true
			}
		}
	}
	return f
}

// hasInlineCSS reports whether inlineCSS(f) is not empty.
func hasInlineCSS(f fmtState) bool {
	return f.resets&resetBold != 0 && !f.bold ||
		f.resets&resetItalic != 0 && !f.italic ||
		f.resets&(resetUnderline|resetStrike) != 0 && !f.underline && !f.strike ||
		f.resets&resetBaseline != 0 && f.vert == baseline ||
		f.highlight != "" || f.hasColor || f.hasSize || f.hasFont
}

// inheritFmt is the run formatting a paragraph carries for its bare text:
// the inheritable properties (color, font family, size, style and
// weight) of its runs' inline CSS, typed.
type inheritFmt struct {
	weightNormal, styleNormal  bool
	hasColor, hasSize, hasFont bool
	color, size                uint32
	font                       string // as declarations reads it back
}

// inheritable is the inheritable part of the inline CSS of a run with
// formatting f, without color when the paragraph has a hyperlink: what
// parsing inlineCSS(f) with declarations and keeping those properties
// gives.
func inheritable(f fmtState, hasLink bool) inheritFmt {
	var in inheritFmt
	if f.hasFont {
		v, keep, unsafe := cssValue(f.font)
		in.font, in.hasFont = v, keep && !unsafe
	}
	in.weightNormal = f.resets&resetBold != 0 && !f.bold
	in.styleNormal = f.resets&resetItalic != 0 && !f.italic
	in.color, in.hasColor = f.color, f.hasColor && !hasLink
	in.size, in.hasSize = f.size, f.hasSize
	return in
}

// hoistable is what a run with formatting f offers its paragraph to
// carry (inheritable), less every property its character style sets:
// the style's span sits inside the paragraph and its CSS overrides the
// paragraph's, so a direct value that differs from the style's must stay
// on the span, where it applies over the style.
func (s *Styles) hoistable(f fmtState, hasLink bool) inheritFmt {
	in := inheritable(f, hasLink)
	if f.characterStyle == "" {
		return in
	}
	c := s.characterProps(f.characterStyle)
	if c.weightSet {
		in.weightNormal = false
	}
	if c.styleSet {
		in.styleNormal = false
	}
	if c.colorSet {
		in.hasColor = false
	}
	if c.sizeSet {
		in.hasSize = false
	}
	if c.fontSet {
		in.hasFont = false
	}
	return in
}

// intersect keeps the properties in and o share with equal values.
func (in *inheritFmt) intersect(o inheritFmt) {
	in.weightNormal = in.weightNormal && o.weightNormal
	in.styleNormal = in.styleNormal && o.styleNormal
	in.hasColor = in.hasColor && o.hasColor && in.color == o.color
	in.hasSize = in.hasSize && o.hasSize && in.size == o.size
	in.hasFont = in.hasFont && o.hasFont && in.font == o.font
}

// keepDistinct restricts paragraph-level sharing to values that survive
// subtraction of the named style. Explicit coincident values stay on runs.
func (in *inheritFmt) keepDistinct(base map[string]string) {
	if in.hasColor && base["color"] == "#"+hex6(in.color) {
		in.hasColor = false
	}
	if in.hasFont && base["font-family"] == in.font {
		in.hasFont = false
	}
	if in.hasSize && base["font-size"] == sizeCSS(in.size) {
		in.hasSize = false
	}
	if base["font-style"] == "normal" {
		in.styleNormal = false
	}
	if base["font-weight"] == "normal" {
		in.weightNormal = false
	}
}

// declare writes the properties into the declaration map m.
func (in inheritFmt) declare(m map[string]string) {
	if in.hasColor {
		m["color"] = "#" + hex6(in.color)
	}
	if in.hasFont {
		m["font-family"] = in.font
	}
	if in.hasSize {
		m["font-size"] = sizeCSS(in.size)
	}
	if in.styleNormal {
		m["font-style"] = "normal"
	}
	if in.weightNormal {
		m["font-weight"] = "normal"
	}
}
