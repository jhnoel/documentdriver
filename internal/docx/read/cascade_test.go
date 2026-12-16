package read

import (
	"fmt"
	"math/big"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/htmlx"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// charFmt is one character's formatting in the properties the projection
// carries, normalised so the markup's CSS and the OOXML compare equal.
type charFmt struct {
	bold, italic, underline, strike bool
	vert                            string // "", "super" or "sub"
	color, size, font, highlight    string
}

// String shows f for a failure message.
func (f charFmt) String() string {
	return fmt.Sprintf("b=%v i=%v u=%v s=%v vert=%q color=%q size=%q font=%q hl=%q",
		f.bold, f.italic, f.underline, f.strike, f.vert, f.color, f.size, f.font, f.highlight)
}

// ooxmlCascade resolves run formatting from the OOXML alone, the way Word
// does for the properties the projection carries: document defaults, the
// paragraph style's chain, the run's character style's chain, then the
// run's direct properties, the last setter winning. It is written apart
// from the projection's own resolver so the property test is independent.
type ooxmlCascade struct {
	styles   map[string]*tree.Node
	def      string
	defaults *tree.Node // w:rPrDefault/w:rPr
}

// newOOXMLCascade indexes the styles part of d.
func newOOXMLCascade(d *model.Document) *ooxmlCascade {
	c := &ooxmlCascade{styles: map[string]*tree.Node{}}
	x, ok := d.Pkg.Part(d.Pkg.StylesPartName())
	if !ok {
		return c
	}
	x.Doc.Node().Walk(func(n *tree.Node) bool {
		switch {
		case model.IsW(n, "style"):
			id, ok := model.Attr(n, "styleId")
			if !ok {
				return true
			}
			if _, dup := c.styles[id]; !dup {
				c.styles[id] = n
			}
			if c.def == "" && model.AttrOr(n, "type") == "paragraph" {
				if v := model.AttrOr(n, "default"); v == "1" || v == "true" {
					c.def = id
				}
			}
		case model.IsW(n, "rPrDefault") && c.defaults == nil:
			c.defaults = model.ChildW(n, "rPr")
		}
		return true
	})
	return c
}

// chain applies the w:rPr of style id's w:basedOn chain to f, base first.
func (c *ooxmlCascade) chain(id string, f *charFmt) {
	var nodes []*tree.Node
	seen := map[string]bool{}
	for id != "" && !seen[id] {
		seen[id] = true
		n := c.styles[id]
		if n == nil {
			break
		}
		nodes = append(nodes, n)
		id = ""
		if b := model.ChildW(n, "basedOn"); b != nil {
			id = model.AttrOr(b, "val")
		}
	}
	for i := len(nodes) - 1; i >= 0; i-- {
		applyRPr(model.ChildW(nodes[i], "rPr"), f)
	}
}

// run resolves run r of paragraph p.
func (c *ooxmlCascade) run(p, r *tree.Node, original bool) charFmt {
	var f charFmt
	applyRPr(c.defaults, &f)
	pStyle := c.def
	if ppr := model.PropertyBag(p, "pPr", original); ppr != nil {
		if ps := model.ChildW(ppr, "pStyle"); ps != nil {
			pStyle = model.AttrOr(ps, "val")
		}
	}
	c.chain(pStyle, &f)
	rpr := model.PropertyBag(r, "rPr", original)
	if rpr != nil {
		if rs := model.ChildW(rpr, "rStyle"); rs != nil {
			if n := c.styles[model.AttrOr(rs, "val")]; n != nil && model.AttrOr(n, "type") == "character" {
				c.chain(model.AttrOr(rs, "val"), &f)
			}
		}
	}
	applyRPr(rpr, &f)
	return f
}

// isOff reports whether an on/off property's w:val turns it off.
func isOff(v string) bool { return v == "0" || v == "false" || v == "off" }

// onOff, underlines and highlightValues are the values of ST_OnOff,
// ST_Underline and ST_HighlightColor (ECMA-376 Part 1, 17.18): a value
// outside them names no formatting Word applies, so the resolver
// leaves it out, as it does a size or font CSS cannot show.
var (
	onOff      = map[string]bool{"": true, "1": true, "0": true, "true": true, "false": true, "on": true, "off": true}
	underlines = map[string]bool{"single": true, "words": true, "double": true, "thick": true, "dotted": true,
		"dottedHeavy": true, "dash": true, "dashedHeavy": true, "dashLong": true, "dashLongHeavy": true,
		"dotDash": true, "dashDotHeavy": true, "dotDotDash": true, "dashDotDotHeavy": true, "wave": true,
		"wavyHeavy": true, "wavyDouble": true, "none": true, "": true, "0": true, "false": true, "off": true}
	highlightValues = map[string]bool{"black": true, "blue": true, "cyan": true, "green": true, "magenta": true,
		"red": true, "yellow": true, "white": true, "darkBlue": true, "darkCyan": true, "darkGreen": true,
		"darkMagenta": true, "darkRed": true, "darkYellow": true, "darkGray": true, "lightGray": true, "none": true}
)

// showableFont reports whether a CSS font-family can hold name.
func showableFont(name string) bool {
	return len(name) <= 127 && !strings.ContainsAny(name, ";<>{}\\!") &&
		!strings.Contains(ascii.Lower(name), "url(") && !ascii.EqualFold(name, "unset") &&
		!strings.ContainsFunc(name, func(r rune) bool { return r < 0x20 || r == 0x7f })
}

// universalMeasure is s:ST_PositiveUniversalMeasure (ECMA-376 Part 1,
// 22.9.2.12), and pointsPerUnit the points in each of its units.
var (
	universalMeasure = regexp.MustCompile(`^([0-9]+(?:\.[0-9]+)?)(mm|cm|in|pt|pc|pi)$`)
	pointsPerUnit    = map[string]*big.Rat{"mm": big.NewRat(360, 127), "cm": big.NewRat(3600, 127), "in": big.NewRat(72, 1),
		"pt": big.NewRat(1, 1), "pc": big.NewRat(12, 1), "pi": big.NewRat(12, 1)}
)

// fontSizePoints is the size in points a w:sz value v stores: its type,
// w:ST_HpsMeasure, is a whole number of half points or a positive
// universal measure, read to the twip (1/20 point). False for a value
// outside the type or outside 0.5pt to 100000pt. It computes in exact
// fractions and shares nothing with read's own conversion
// (model.HpsMeasure).
func fontSizePoints(v string) (string, bool) {
	size := new(big.Rat)
	if hp, ok := model.ParseU32(v); ok {
		size.SetFrac64(int64(hp), 2)
	} else {
		m := universalMeasure.FindStringSubmatch(v)
		if m == nil {
			return "", false
		}
		if _, ok := size.SetString(m[1]); !ok {
			return "", false
		}
		size.Mul(size, pointsPerUnit[m[2]])
		// To the nearest twip: floor(20 * size + 1/2) / 20.
		size.Mul(size, big.NewRat(20, 1)).Add(size, big.NewRat(1, 2))
		size.SetFrac(new(big.Int).Quo(size.Num(), size.Denom()), big.NewInt(20))
	}
	if size.Cmp(big.NewRat(1, 2)) < 0 || size.Cmp(big.NewRat(100000, 1)) > 0 {
		return "", false
	}
	return strings.TrimSuffix(strings.TrimRight(size.FloatString(2), "0"), "."), true
}

// applyRPr applies the properties of the w:rPr rpr (nil for none) to f.
// A value outside its type, or one CSS cannot show, is left out: the
// character keeps what the cascade gave it so far.
func applyRPr(rpr *tree.Node, f *charFmt) {
	if rpr == nil {
		return
	}
	for n := range rpr.ChildrenSeq() {
		if !model.IsElement(n) {
			continue
		}
		v := model.AttrOr(n, "val")
		switch n.Local() {
		case "b":
			if onOff[v] {
				f.bold = !isOff(v)
			}
		case "i":
			if onOff[v] {
				f.italic = !isOff(v)
			}
		case "u":
			if underlines[v] {
				f.underline = !isOff(v) && v != "none"
			}
		case "strike":
			if onOff[v] {
				f.strike = !isOff(v)
			}
		case "vertAlign":
			switch v {
			case "superscript":
				f.vert = "super"
			case "subscript":
				f.vert = "sub"
			case "baseline":
				f.vert = ""
			}
		case "color":
			if len(v) == 6 && strings.Trim(ascii.Lower(v), "0123456789abcdef") == "" {
				f.color = "#" + ascii.Lower(v)
			}
		case "sz":
			if size, ok := fontSizePoints(v); ok {
				f.size = size + "pt"
			}
		case "rFonts":
			// An empty name names no font: the next attribute, else
			// what the cascade gave so far.
			for _, a := range []string{"ascii", "hAnsi"} {
				if name := strings.Trim(strings.TrimSpace(model.AttrOr(n, a)), `'"`); name != "" {
					if showableFont(strings.TrimSpace(model.AttrOr(n, a))) {
						f.font = name
					}
					break
				}
			}
		case "highlight":
			if highlightValues[v] {
				f.highlight = v
				if v == "none" {
					f.highlight = ""
				}
			}
		}
	}
}

// cssDecls parses a style attribute or catalog entry into a map.
func cssDecls(css string) map[string]string {
	m := map[string]string{}
	for part := range strings.SplitSeq(css, ";") {
		k, v, ok := strings.Cut(part, ":")
		if ok {
			m[strings.TrimSpace(k)] = strings.TrimSpace(v)
		}
	}
	return m
}

// overlay sets the declarations of css on m: "unset" removes one.
func overlay(m map[string]string, css string) map[string]string {
	out := make(map[string]string, len(m))
	for k, v := range m {
		out[k] = v
	}
	for k, v := range cssDecls(css) {
		if v == "unset" {
			delete(out, k)
		} else {
			out[k] = v
		}
	}
	return out
}

// highlightNames maps the projection's highlight CSS colors to the
// ST_HighlightColor names.
var highlightNames = map[string]string{
	"#000000": "black", "#0000ff": "blue", "#00ffff": "cyan", "#00ff00": "green",
	"#ff00ff": "magenta", "#ff0000": "red", "#ffff00": "yellow", "#ffffff": "white",
	"#000080": "darkBlue", "#008080": "darkCyan", "#008000": "darkGreen",
	"#800080": "darkMagenta", "#800000": "darkRed", "#808000": "darkYellow",
	"#808080": "darkGray", "#c0c0c0": "lightGray",
}

// cssFmt is the formatting the resolved declarations m give a character.
func cssFmt(m map[string]string) charFmt {
	f := charFmt{
		bold:   m["font-weight"] == "bold",
		italic: m["font-style"] == "italic",
		size:   m["font-size"],
		font:   strings.Trim(m["font-family"], `'"`),
	}
	for tok := range strings.FieldsSeq(m["text-decoration"]) {
		f.underline = f.underline || tok == "underline"
		f.strike = f.strike || tok == "line-through"
	}
	if v := m["vertical-align"]; v == "super" || v == "sub" {
		f.vert = v
	}
	if c := m["color"]; c != "" {
		f.color = ascii.Lower(c)
	}
	if h := m["--docx-highlight"]; h != "" && h != "none" {
		f.highlight = h
	}
	if h, ok := m["background-color"]; ok {
		f.highlight = highlightNames[ascii.Lower(h)]
	}
	return f
}

// markupChars walks a paragraph element of read's markup and returns
// its characters with the formatting the CSS cascade gives each: the
// paragraph's catalog style (or the default style), the paragraph's
// style delta, then each formatting tag inward, a span's character
// style (data-style) before its own style attribute. Nested paragraphs
// and generated content (equations, note labels, image placeholders)
// are left out, as the OOXML side has no w:t for them.
func markupChars(el *htmlx.Node, catalog map[string]string, def string) (text []rune, fmts []charFmt) {
	style, has := el.Attr("data-style")
	if !has {
		style = def
	}
	base := overlay(cssDecls(catalog[style]), attrOr(el, "style"))
	var walk func(n *htmlx.Node, m map[string]string)
	walk = func(n *htmlx.Node, m map[string]string) {
		for _, k := range n.Kids {
			if k.Tag == "" {
				for _, r := range k.Text {
					text = append(text, r)
					fmts = append(fmts, cssFmt(m))
				}
				continue
			}
			km := m
			switch k.Tag {
			case "p", "h1", "h2", "h3", "h4", "h5", "h6", "equation", "img":
				continue
			case "span":
				if _, gen := k.Attr("data-image-unavailable"); gen {
					continue
				}
				if id, has := k.Attr("data-style"); has {
					km = overlay(km, catalog[id])
				}
				km = overlay(km, attrOr(k, "style"))
			case "sup", "sub":
				if _, note := k.Attr("data-note"); note {
					continue
				}
				km = overlay(km, "vertical-align:"+map[string]string{"sup": "super", "sub": "sub"}[k.Tag])
			case "b":
				km = overlay(km, "font-weight:bold")
			case "i":
				km = overlay(km, "font-style:italic")
			case "u", "s":
				tok := map[string]string{"u": "underline", "s": "line-through"}[k.Tag]
				cur := strings.ReplaceAll(km["text-decoration"], "none", "")
				km = overlay(km, "text-decoration:"+strings.TrimSpace(cur+" "+tok))
			}
			walk(k, km)
		}
	}
	walk(el, base)
	return text, fmts
}

// attrOr is n's attribute name, or "".
func attrOr(n *htmlx.Node, name string) string {
	v, _ := n.Attr(name)
	return v
}

// ooxmlChars returns the characters of paragraph p's own runs (not those
// of a nested paragraph) in the view's text, each with its formatting.
func ooxmlChars(c *ooxmlCascade, p *tree.Node, original bool) (text []rune, fmts []charFmt, styled bool) {
	p.Walk(func(n *tree.Node) bool {
		switch {
		case n == p:
			return true
		case model.IsW(n, "p"):
			return false
		case model.IsW(n, "r"):
			f := c.run(p, n, original)
			if rpr := model.PropertyBag(n, "rPr", original); rpr != nil && model.ChildW(rpr, "rStyle") != nil {
				for k := range rpr.ChildrenSeq() {
					if model.IsElement(k) && k.Local() != "rStyle" {
						styled = true
					}
				}
			}
			for k := range n.ChildrenSeq() {
				var s string
				switch {
				case model.IsW(k, "t"), model.IsW(k, "delText"):
					s = k.Text()
				case model.IsW(k, "tab"):
					s = "\t"
				case model.IsW(k, "softHyphen"):
					s = "\u00ad"
				case model.IsW(k, "noBreakHyphen"):
					s = "\u2011"
				}
				for _, r := range s {
					text = append(text, r)
					fmts = append(fmts, f)
				}
			}
			return false
		}
		return true
	})
	return text, fmts, styled
}

// cascadeStats counts what checkCascade compared in one document.
type cascadeStats struct {
	// Paragraphs and Chars were compared; Skipped paragraphs hold
	// content the comparison leaves out (their texts differ).
	Paragraphs, Chars, Skipped int
	// Mismatches are the characters whose formatting differs, with the
	// first few described in Examples.
	Mismatches int
	Examples   []string
}

// checkCascade reads b in view and compares, for every body paragraph
// with a run that has a character style and direct properties (every
// paragraph when all is set), the formatting the markup's CSS cascade
// gives each character with the formatting the OOXML cascade gives it.
func checkCascade(t *testing.T, b []byte, viewName string, all bool) cascadeStats {
	t.Helper()
	var st cascadeStats
	d, err := model.OpenDocument(b)
	if err != nil {
		return st
	}
	r, err := Read(b, "document", viewName, Options{Equation: latexStub})
	if err != nil {
		return st
	}
	markup, _ := r.Value["markup"].(string)
	catalog := map[string]string{}
	if s, ok := r.Value["styles"].(map[string]string); ok {
		catalog = s
	} else if s, ok := r.Value["styles"].(Object); ok {
		for k, v := range s {
			catalog[k], _ = v.(string)
		}
	}
	def, _ := r.Value["default_style"].(string)
	root, err := htmlx.ParseHTML(markup, htmlx.Options{Aside: true})
	if err != nil {
		t.Fatalf("parse markup: %v", err)
	}
	byID := map[string]*htmlx.Node{}
	var find func(n *htmlx.Node)
	find = func(n *htmlx.Node) {
		for _, k := range n.Kids {
			switch k.Tag {
			case "p", "h1", "h2", "h3", "h4", "h5", "h6":
				if id, ok := k.Attr("id"); ok {
					byID[id] = k
				}
			}
			find(k)
		}
	}
	find(root)
	original := viewName == "original"
	cascade := newOOXMLCascade(d)
	// A paragraph the markup shows inside the next one (its mark
	// deleted) has no element of its own: its characters lead the
	// next paragraph's.
	var pendText []rune
	var pend []charFmt
	pendStyled := false
	ids := d.ParaIDs().IDs
	for _, p := range d.XML.AllParagraphs() {
		id := ids[p]
		text, fmts, s := ooxmlChars(cascade, p, original)
		pendText, pend, pendStyled = append(pendText, text...), append(pend, fmts...), pendStyled || s
		el := byID[id.ID]
		if el == nil {
			continue
		}
		wantText, want, styled := pendText, pend, pendStyled
		pendText, pend, pendStyled = nil, nil, false
		if !styled && !all {
			continue
		}
		gotText, got := markupChars(el, catalog, def)
		if string(gotText) != string(wantText) {
			st.Skipped++
			continue
		}
		st.Paragraphs++
		for i := range want {
			st.Chars++
			if want[i] != got[i] {
				st.Mismatches++
				if len(st.Examples) < 3 {
					st.Examples = append(st.Examples, fmt.Sprintf("%s char %d %q: markup %v, OOXML %v",
						id.ID, i, wantText[i], got[i], want[i]))
				}
			}
		}
	}
	return st
}

// charStyleDoc is a document whose one run has the character style
// Emph (italic) and cancels its italic directly, as Word shows upright.
func charStyleDoc(t *testing.T, rpr string) []byte {
	styles := `<w:styles xmlns:w="` + nsW + `">` +
		`<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:sz w:val="24"/></w:rPr></w:style>` +
		`<w:style w:type="character" w:styleId="Emph"><w:name w:val="Emph"/><w:rPr><w:i/><w:b/><w:color w:val="FF0000"/><w:sz w:val="30"/><w:rFonts w:ascii="Arial"/></w:rPr></w:style>` +
		`</w:styles>`
	return buildDocx(t,
		part{"word/document.xml", docHead + `<w:p w14:paraId="2C078E63"><w:r><w:rPr><w:rStyle w:val="Emph"/>` + rpr + `</w:rPr><w:t>upright</w:t></w:r></w:p>` + docTail},
		part{"word/styles.xml", styles})
}

// TestCharacterStyleOverride reads runs whose direct properties cancel
// or change what their character style gives, one property at a time:
// the override must sit on the style's span, where it applies over the
// style, never on the paragraph, which the span's style overrides.
func TestCharacterStyleOverride(t *testing.T) {
	for _, c := range []struct{ rpr, want string }{
		{`<w:i w:val="0"/>`, `<span data-style="Emph" style="font-style:normal;">upright</span>`},
		{`<w:b w:val="0"/>`, `<span data-style="Emph" style="font-weight:normal;">upright</span>`},
		{`<w:color w:val="0000FF"/>`, `<span data-style="Emph" style="color:#0000FF;">upright</span>`},
		{`<w:sz w:val="20"/>`, `<span data-style="Emph" style="font-size:10pt;">upright</span>`},
		{`<w:rFonts w:ascii="Courier"/>`, `<span data-style="Emph" style="font-family:Courier;">upright</span>`},
	} {
		b := charStyleDoc(t, c.rpr)
		r, err := Read(b, "document", "", Options{})
		if err != nil {
			t.Fatal(err)
		}
		if m := r.Value["markup"].(string); !strings.Contains(m, c.want) {
			t.Errorf("%s: markup %s, want %s", c.rpr, m, c.want)
		}
		for _, v := range []string{"", "final", "original"} {
			if st := checkCascade(t, b, v, true); st.Chars == 0 || st.Mismatches != 0 {
				t.Errorf("%s view %q: %+v", c.rpr, v, st)
			}
		}
	}
}

// TestCharacterStyleCascadeShapes checks the cascade property on the
// paragraph shapes the projection renders apart: a paragraph whose
// runs share a direct override that one run's character style also
// sets, and paragraphs with no paragraph style to carry the document
// defaults (no default style, and a style id the styles part lacks).
func TestCharacterStyleCascadeShapes(t *testing.T) {
	emph := `<w:style w:type="character" w:styleId="Emph"><w:name w:val="Emph"/><w:rPr><w:i/><w:color w:val="FF0000"/></w:rPr></w:style>`
	defaults := `<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/><w:b/></w:rPr></w:rPrDefault></w:docDefaults>`
	normal := `<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>`
	for _, c := range []struct{ name, styles, body string }{
		{"shared override", defaults + normal + emph,
			`<w:p w14:paraId="00000001"><w:r><w:rPr><w:i w:val="0"/><w:color w:val="00FF00"/></w:rPr><w:t>plain </w:t></w:r>` +
				`<w:r><w:rPr><w:rStyle w:val="Emph"/><w:i w:val="0"/><w:color w:val="00FF00"/></w:rPr><w:t>styled</w:t></w:r></w:p>`},
		{"no default style", defaults + emph,
			`<w:p w14:paraId="00000001"><w:r><w:t>plain </w:t></w:r><w:r><w:rPr><w:rStyle w:val="Emph"/><w:i w:val="0"/></w:rPr><w:t>styled</w:t></w:r></w:p>`},
		{"missing paragraph style", defaults + normal + emph,
			`<w:p w14:paraId="00000001"><w:pPr><w:pStyle w:val="Gone"/></w:pPr><w:r><w:rPr><w:rStyle w:val="Emph"/><w:color w:val="0000FF"/></w:rPr><w:t>styled</w:t></w:r></w:p>`},
		{"style unsets a default", defaults + emph + `<w:style w:type="character" w:styleId="Thin"><w:name w:val="Thin"/><w:rPr><w:b w:val="0"/><w:sz w:val="30"/></w:rPr></w:style>`,
			`<w:p w14:paraId="00000001"><w:r><w:t>plain </w:t></w:r><w:r><w:rPr><w:rStyle w:val="Thin"/><w:color w:val="0000FF"/></w:rPr><w:t>thin</w:t></w:r></w:p>`},
		{"reset after a set in one style", defaults + normal + emph,
			`<w:p w14:paraId="00000001"><w:r><w:rPr><w:rStyle w:val="Emph"/><w:i/></w:rPr><w:t>on </w:t></w:r>` +
				`<w:r><w:rPr><w:rStyle w:val="Emph"/><w:i w:val="0"/></w:rPr><w:t>off</w:t></w:r></w:p>`},
		{"deleted paragraph mark", defaults + normal + emph,
			`<w:p w14:paraId="00000001"><w:pPr><w:rPr><w:del w:id="9" w:author="a"/></w:rPr></w:pPr><w:r><w:t>one </w:t></w:r></w:p>` +
				`<w:p w14:paraId="00000002"><w:r><w:rPr><w:rStyle w:val="Emph"/><w:i w:val="0"/></w:rPr><w:t>two</w:t></w:r></w:p>`},
	} {
		b := buildDocx(t,
			part{"word/document.xml", docHead + c.body + docTail},
			part{"word/styles.xml", `<w:styles xmlns:w="` + nsW + `">` + c.styles + `</w:styles>`})
		for _, v := range []string{"", "final", "original"} {
			if st := checkCascade(t, b, v, true); st.Chars == 0 || st.Mismatches != 0 {
				r, _ := Read(b, "document", v, Options{})
				t.Errorf("%s view %q: %+v\n%v\n%v", c.name, v, st, r.Value["markup"], r.Value["styles"])
			}
		}
	}
}

// TestEmptyFontName reads runs whose w:rFonts names an empty font
// (font-name-is-empty.docx): the empty name gives no font family, and
// the run keeps its other properties; an empty w:ascii falls back to
// w:hAnsi. A style's empty font likewise gives its CSS no font-family.
func TestEmptyFontName(t *testing.T) {
	styles := `<w:styles xmlns:w="` + nsW + `">` +
		`<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:rFonts w:ascii="Calibri"/><w:sz w:val="22"/></w:rPr></w:style>` +
		`<w:style w:type="character" w:styleId="Blank"><w:name w:val="Blank"/><w:rPr><w:rFonts w:ascii=""/><w:i/></w:rPr></w:style>` +
		`</w:styles>`
	body := `<w:p w14:paraId="00000001"><w:r><w:rPr><w:rFonts w:ascii="" w:cs="" w:hAnsi=""/><w:b/><w:color w:val="00FF00"/></w:rPr><w:t>End</w:t></w:r>` +
		`<w:r><w:rPr><w:rFonts w:ascii="" w:hAnsi="Courier"/><w:color w:val="00FF00"/></w:rPr><w:t>.</w:t></w:r>` +
		`<w:r><w:rPr><w:rStyle w:val="Blank"/></w:rPr><w:t>x</w:t></w:r></w:p>`
	b := buildDocx(t, part{"word/document.xml", docHead + body + docTail}, part{"word/styles.xml", styles})
	r, err := Read(b, "document", "", Options{})
	if err != nil {
		t.Fatal(err)
	}
	m := r.Value["markup"].(string)
	for _, w := range []string{`<b>End</b>`, `color:#00FF00;`, `font-family:Courier;`} {
		if !strings.Contains(m, w) {
			t.Errorf("markup %s lacks %s", m, w)
		}
	}
	if css := fmt.Sprint(r.Value["styles"]); strings.Contains(css, "font-family:;") {
		t.Errorf("styles %s give an empty font-family", css)
	}
	for _, v := range []string{"", "final", "original"} {
		if st := checkCascade(t, b, v, true); st.Chars == 0 || st.Mismatches != 0 {
			t.Errorf("view %q: %+v\n%s", v, st, m)
		}
	}
}

// TestBadRunValues reads runs with one run property value read cannot
// show each: that property alone is left out (the text shows what it
// inherits), the run keeps its others, and one read note names it.
func TestBadRunValues(t *testing.T) {
	styles := `<w:styles xmlns:w="` + nsW + `">` +
		`<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:rFonts w:ascii="Calibri"/><w:sz w:val="22"/><w:color w:val="111111"/></w:rPr></w:style>` +
		`<w:style w:type="character" w:styleId="Odd"><w:name w:val="Odd"/><w:rPr><w:sz w:val="0"/><w:i/></w:rPr></w:style>` +
		`</w:styles>`
	runs := []struct{ rpr, want, note string }{
		{`<w:sz w:val="0"/><w:b/>`, `<b>ab</b>`, `w:sz "0" is not a font size read can show (0.5pt to 100000pt)`},
		{`<w:sz w:val="400002"/><w:b/>`, `<b>ab</b>`, `w:sz "400002" is not a font size`},
		{`<w:rFonts w:ascii="Bad!Font"/><w:i/>`, `<i>c</i>`, `w:rFonts "Bad!Font" is a font name CSS cannot hold`},
		{`<w:rFonts w:ascii="url(x)"/><w:u/>`, `<u>d</u>`, `w:rFonts "url(x)" is a font name CSS cannot hold`},
		{`<w:color w:val="#004080"/><w:strike/>`, `<s>e</s>`, `w:color "#004080" is not a color (six hex digits or auto)`},
		{`<w:b w:val="maybe"/><w:color w:val="00FF00"/>`, `<span style="color:#00FF00;">f</span>`, `w:b "maybe" is not an on/off value`},
		{`<w:vertAlign w:val="up"/><w:i/>`, `<i>g</i>`, `w:vertAlign "up" is not a vertical alignment`},
		{`<w:highlight w:val="orange"/><w:b/>`, `<b>hj</b>`, `w:highlight "orange" is not a highlight color`},
		{`<w:u w:val="squiggle"/><w:b/>`, `<b>hj</b>`, `w:u "squiggle" is not an underline style`},
		{`<w:rStyle w:val="Odd"/>`, `<span data-style="Odd">k</span>`, `w:sz "0" is not a font size`},
	}
	body := `<w:p w14:paraId="00000001">`
	for i, r := range runs {
		body += `<w:r><w:rPr>` + r.rpr + `</w:rPr><w:t>` + string(rune('a'+i+i/8)) + `</w:t></w:r>`
	}
	body += `</w:p>`
	b := buildDocx(t, part{"word/document.xml", docHead + body + docTail}, part{"word/styles.xml", styles})
	r, err := Read(b, "document", "", Options{})
	if err != nil {
		t.Fatal(err)
	}
	m := r.Value["markup"].(string)
	notes := fmt.Sprint(r.Notes)
	for _, c := range runs {
		if !strings.Contains(m, c.want) {
			t.Errorf("%s: markup %s lacks %s", c.rpr, m, c.want)
		}
		if !strings.Contains(notes, c.note) {
			t.Errorf("%s: notes %s lack %s", c.rpr, notes, c.note)
		}
	}
	if css := fmt.Sprint(r.Value["styles"]); strings.Contains(css, "font-size:0pt") {
		t.Errorf("styles %s show the bad size", css)
	}
	for _, v := range []string{"", "final", "original"} {
		if st := checkCascade(t, b, v, true); st.Chars == 0 || st.Mismatches != 0 {
			t.Errorf("view %q: %+v\n%s", v, st, m)
		}
	}
}

// TestCascadeSizes checks both sides of the cascade property on each form
// of a font size (w:ST_HpsMeasure): read and the test's own resolver
// give the size written here.
func TestCascadeSizes(t *testing.T) {
	for _, c := range []struct{ val, want string }{
		{"40", "20pt"}, {"21", "10.5pt"}, {"20pt", "20pt"}, {"11.3pt", "11.3pt"}, {"0.5in", "36pt"},
		{"1cm", "28.35pt"}, {"10mm", "28.35pt"}, {"2pc", "24pt"}, {"1pi", "12pt"}, {"100pt", "100pt"},
		{"0.1pt", ""}, {"-20pt", ""}, {"20px", ""}, {"0", ""},
	} {
		if got, ok := fontSizePoints(c.val); ok != (c.want != "") || ok && got+"pt" != c.want {
			t.Errorf("%s: the resolver gives %q, want %q", c.val, got, c.want)
		}
		b := buildDocx(t, part{"word/document.xml", docHead + `<w:p w14:paraId="00000001"><w:r><w:rPr><w:sz w:val="` + c.val + `"/></w:rPr><w:t>a</w:t></w:r></w:p>` + docTail})
		r, err := Read(b, "document", "", Options{})
		if err != nil {
			t.Fatal(err)
		}
		m := r.Value["markup"].(string)
		if c.want == "" && strings.Contains(m, "font-size") || c.want != "" && !strings.Contains(m, "font-size:"+c.want+";") {
			t.Errorf("%s: markup %s, want size %q", c.val, m, c.want)
		}
		if st := checkCascade(t, b, "", true); st.Chars != 1 || st.Mismatches != 0 {
			t.Errorf("%s: %+v", c.val, st)
		}
	}
}

// TestCascadeCorpus is the property: on every corpus paragraph (body
// paragraphs with an address), each character's formatting resolved
// from read's markup (paragraph style, paragraph delta, character style
// span, inline tags and styles) equals its formatting resolved from the
// OOXML (document defaults, paragraph style, character style, direct
// properties; a value read cannot show left out), in all three views.
// Needs DOCX_CORPUS.
func TestCascadeCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths, err := filepath.Glob(filepath.Join(dir, "*", "*.docx"))
	if err != nil {
		t.Fatal(err)
	}
	results := corpustest.Run(t, corpustest.Files(paths, dir), func(t *testing.T, f corpustest.File, st *cascadeStats) {
		b, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		for _, v := range []string{"", "final", "original"} {
			s := checkCascade(t, b, v, true)
			st.Paragraphs += s.Paragraphs
			st.Chars += s.Chars
			st.Skipped += s.Skipped
			st.Mismatches += s.Mismatches
			for _, e := range s.Examples {
				t.Errorf("view %q: %s", v, e)
			}
		}
	})
	var sum cascadeStats
	for _, r := range results {
		sum.Paragraphs += r.Value.Paragraphs
		sum.Chars += r.Value.Chars
		sum.Skipped += r.Value.Skipped
		sum.Mismatches += r.Value.Mismatches
	}
	t.Logf("compared %d paragraphs, %d characters; skipped %d paragraphs; %d characters differ",
		sum.Paragraphs, sum.Chars, sum.Skipped, sum.Mismatches)
	if !corpustest.Sharded() && sum.Chars == 0 {
		t.Error("no corpus paragraph was compared")
	}
}

// TestStyleNotesInOrder reads a document whose styles, used by no paragraph,
// each hold a color read cannot show: the notes come in style id order, so
// the same file always reads as the same bytes.
func TestStyleNotesInOrder(t *testing.T) {
	styles := `<w:styles xmlns:w="` + nsW + `">`
	var want []string
	for i := range 12 {
		styles += fmt.Sprintf(`<w:style w:type="paragraph" w:styleId="S%02d"><w:rPr><w:color w:val="#0000%02d"/></w:rPr></w:style>`, 11-i, 11-i)
		want = append(want, fmt.Sprintf(`w:color "#0000%02d"`, i))
	}
	styles += `</w:styles>`
	body := `<w:p w14:paraId="00000001"><w:r><w:t>a</w:t></w:r></w:p>`
	b := buildDocx(t, part{"word/document.xml", docHead + body + docTail}, part{"word/styles.xml", styles})
	for _, kind := range []string{"document", "styles"} {
		r, err := Read(b, kind, "", Options{})
		if err != nil {
			t.Fatal(err)
		}
		var got []string
		for _, n := range r.Notes {
			if v, _, ok := strings.Cut(n.Reason, " is not a color"); ok {
				got = append(got, v)
			}
		}
		if !slices.Equal(got, want) {
			t.Errorf("%s: color notes %q, want %q", kind, got, want)
		}
	}
}
