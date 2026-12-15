package view

import (
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// indentSide is one of a w:ind's three indents (start margin, end
// margin, first line) as read shows it: the CSS property, the twips
// attributes that state it (the transitional name first, then the
// strict one) and the character-unit attributes that override them.
type indentSide struct {
	css   string
	twips [2]string
	chars []int
}

// indentSides are the w:ind indents read shows (ECMA-376 Part 1
// §17.3.1.12): w:left and w:start name the same start margin, w:right
// and w:end the same end margin; w:firstLine and w:hanging are the
// first line's offset, w:hanging winning when both are given. A
// nonzero character-unit attribute (w:leftChars or w:startChars,
// w:rightChars or w:endChars, w:firstLineChars or w:hangingChars)
// overrides the twips of its indent; zero leaves the twips in effect,
// which is how Word cancels a style's character indent.
var indentSides = [3]indentSide{
	{"margin-left", [2]string{"left", "start"}, []int{0}},
	{"margin-right", [2]string{"right", "end"}, []int{1}},
	{"text-indent", [2]string{"firstLine", "hanging"}, []int{2, 3}},
}

// indentCharsNames are the character-unit attributes a w:ind may hold:
// each is resolved under its first name, and w:startChars and
// w:endChars, the strict names of w:leftChars and w:rightChars, count
// as them ("" for none).
var indentCharsNames = [4][2]string{{"leftChars", "startChars"}, {"rightChars", "endChars"}, {"firstLineChars", ""}, {"hangingChars", ""}}

// indentState is the paragraph indent a cascade of property layers
// (document defaults, the style chain, the paragraph's own) gives,
// attribute by attribute: each indent's CSS value from the last layer
// that states it in twips ("" when that layer's value cannot be read
// faithfully: w:left and w:start both given and different), and each
// character-unit attribute's value, in hundredths of a character, from
// the last layer stating it (zero: the twips are in effect).
type indentState struct {
	twips [3]string
	chars [4]int64
}

// add applies w:ind element ind, one layer of the cascade, to st.
func (st *indentState) add(ind *tree.Node) {
	if ind == nil {
		return
	}
	for i := range indentSides {
		if v, ok := indentTwipsCSS(ind, i); ok {
			st.twips[i] = v
		}
	}
	for i, names := range indentCharsNames {
		given, value := false, int64(0)
		for _, n := range names {
			if n == "" {
				continue
			}
			if v, ok := model.ParseI64(model.AttrOr(ind, n)); ok {
				given = true
				if value == 0 {
					value = v
				}
			}
		}
		if given {
			st.chars[i] = value
		}
	}
}

// indentTwipsCSS returns the CSS value w:ind element ind states in
// twips for indentSides[i], and false when it states none. The first
// line's offset is w:hanging (shown negative, a zero as -0pt) when
// that is given, else w:firstLine; a margin is w:left or w:start,
// "" when both are given and differ.
func indentTwipsCSS(ind *tree.Node, i int) (string, bool) {
	side := indentSides[i]
	if side.css == "text-indent" {
		if v, ok := model.TwipsMeasure(model.AttrOr(ind, "hanging")); ok && v >= 0 {
			return "-" + formatFloat(float64(v)/20) + "pt", true
		}
		if v, ok := model.TwipsMeasure(model.AttrOr(ind, "firstLine")); ok {
			return formatFloat(float64(v)/20) + "pt", true
		}
		return "", false
	}
	a, aok := model.TwipsMeasure(model.AttrOr(ind, side.twips[0]))
	b, bok := model.TwipsMeasure(model.AttrOr(ind, side.twips[1]))
	switch {
	case aok && bok && a != b:
		return "", true
	case !aok && !bok:
		return "", false
	case !aok:
		a = b
	}
	return formatFloat(float64(a)/20) + "pt", true
}

// declare sets m's indent declarations from st: an indent whose
// character-unit form is in effect is left out (its length depends on
// the font's character width, which read does not derive), as is one
// no layer states in a form read can show.
func (st *indentState) declare(m map[string]string) {
	for i, side := range indentSides {
		delete(m, side.css)
		if st.charsFor(side) {
			continue
		}
		if v := st.twips[i]; v != "" {
			m[side.css] = v
		}
	}
}

// charsFor reports whether a nonzero character-unit attribute of side
// is in effect in st.
func (st *indentState) charsFor(side indentSide) bool {
	for _, n := range side.chars {
		if st.chars[n] != 0 {
			return true
		}
	}
	return false
}

// indentCharsKeys are the keys of data-indent-chars, by indentSides
// index: the start margin, the end margin and the first line.
var indentCharsKeys = [3]string{"left", "right", "first-line"}

// charsAttr is the value of the data-indent-chars attribute read shows
// on a paragraph whose indent state is st: each indent whose
// character-unit form is in effect, as "key:number" joined by ";" in
// indentSides order, the number the stored hundredths of a character
// divided by 100 ("left:2;first-line:-1.5"). The first line is
// w:hangingChars, shown negative, when that is nonzero, else
// w:firstLineChars, as w:hanging wins over w:firstLine. "" when no
// character unit is in effect.
func (st *indentState) charsAttr() string {
	var b strings.Builder
	for i, side := range indentSides {
		if !st.charsFor(side) {
			continue
		}
		v := st.chars[side.chars[0]]
		if len(side.chars) > 1 && st.chars[side.chars[1]] != 0 {
			v = -st.chars[side.chars[1]]
		}
		if b.Len() > 0 {
			b.WriteByte(';')
		}
		b.WriteString(indentCharsKeys[i] + ":" + hundredths(v))
	}
	return b.String()
}

// hundredths writes v hundredths as a decimal number, exactly: "2" for
// 200, "1.5" for 150, "-0.05" for -5.
func hundredths(v int64) string {
	sign := ""
	u := uint64(v) //nolint:gosec // G115: two's complement, negated below for a negative v (MinInt64 included)
	if v < 0 {
		sign, u = "-", -u
	}
	whole, frac := u/100, u%100
	s := sign + strconv.FormatUint(whole, 10)
	switch {
	case frac == 0:
		return s
	case frac%10 == 0:
		return s + "." + strconv.FormatUint(frac/10, 10)
	case frac < 10:
		return s + ".0" + strconv.FormatUint(frac, 10)
	}
	return s + "." + strconv.FormatUint(frac, 10)
}

// paragraphCascade adds to m the paragraph CSS of the document
// defaults, then style id's w:basedOn chain (when has), then ppr (the
// paragraph's own properties, nil for none), the last setter winning;
// the indents resolve across the layers attribute by attribute
// (indentState). It returns the indent state.
func (s *Styles) paragraphCascade(id string, has bool, ppr *tree.Node, m map[string]string) indentState {
	var st indentState
	layer := func(p *tree.Node) {
		collectCSS(p, false, m)
		st.add(model.ChildW(p, "ind"))
	}
	if s.pDefault != nil {
		if p := model.ChildW(s.pDefault, "pPr"); p != nil {
			layer(p)
		}
	}
	if s.x != nil && has {
		for _, n := range s.chain(id) {
			if p := model.ChildW(n, "pPr"); p != nil {
				layer(p)
			}
		}
	}
	if ppr != nil {
		layer(ppr)
	}
	st.declare(m)
	return st
}
