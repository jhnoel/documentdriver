package inherit

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/theme"
	"github.com/jhnoel/documentdriver/internal/vsdx/units"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// themeValFunc is the opening of a THEMEVAL formula.
const themeValFunc = "THEMEVAL("

// themeVal is one parsed THEMEVAL formula, THEMEVAL(["name"][,default])
// (the ShapeSheet reference, themeval-function.md): the theme property
// it names ("" for none) and its default, the second argument as
// stored.
type themeVal struct {
	name       string
	def        string
	hasDefault bool
}

// parseThemeVal parses f as a whole THEMEVAL formula: THEMEVAL(),
// THEMEVAL("name") or THEMEVAL(["name"],default), where the outer
// parentheses enclose the rest of f. Anything else (THEMEVAL(3), a
// THEMEVAL inside another expression) reports false.
func parseThemeVal(f string) (themeVal, bool) {
	if !strings.HasPrefix(f, themeValFunc) || !strings.HasSuffix(f, ")") {
		return themeVal{}, false
	}
	in := f[len(themeValFunc) : len(f)-1]
	if !balanced(in) {
		return themeVal{}, false
	}
	var tv themeVal
	if strings.HasPrefix(in, `"`) {
		end := strings.IndexByte(in[1:], '"')
		if end <= 0 {
			return themeVal{}, false
		}
		tv.name, in = in[1:1+end], in[2+end:]
	}
	if in == "" {
		return tv, true
	}
	if in[0] != ',' || len(in) == 1 {
		return themeVal{}, false
	}
	tv.def, tv.hasDefault = in[1:], true
	return tv, true
}

// balanced reports whether the parentheses of s outside its quoted
// strings close every one they open and never close more, so that s
// is the argument list of one call.
func balanced(s string) bool {
	depth := 0
	quoted := false
	for i := 0; i < len(s); i++ {
		switch c := s[i]; {
		case c == '"':
			quoted = !quoted
		case quoted:
		case c == '(':
			depth++
		case c == ')':
			depth--
			if depth < 0 {
				return false
			}
		}
	}
	return depth == 0 && !quoted
}

// inheritedFormula returns the THEMEVAL formula s inherits for the cell
// at k from its master shape or style chain: the first sheet on the
// chain Cell follows, s's own left out, that stores the cell with a
// formula other than F="Inh". It reports false when that formula is
// not a whole THEMEVAL formula (parseThemeVal), when no sheet stores
// one or when a Del="1" blocks the chain.
func (r *Resolver) inheritedFormula(s *Shape, k sheet.Key) (themeVal, bool) {
	if r == nil || s == nil {
		return themeVal{}, false
	}
	var master *Shape
	if ms, ok := r.MasterShape(s); ok {
		master = ms
	}
	if master != nil && master.Sheet != nil {
		if master.Sheet.Deleted(k) {
			return themeVal{}, false
		}
		if c, ok := master.Sheet.Cell(k); ok && !c.Inherited() {
			return cellThemeVal(c)
		}
	}
	category := vsd.StyleCategory(k.Section, k.Cell)
	if category == vsd.NoStyle {
		return themeVal{}, false
	}
	id, ok := styleStart(s, master, category)
	if !ok {
		return themeVal{}, false
	}
	var tv themeVal
	found := false
	visit := func(sh *sheet.Sheet) bool {
		if sh == nil {
			return false
		}
		if sh.Deleted(k) {
			return true
		}
		if c, ok := sh.Cell(k); ok && !c.Inherited() {
			tv, found = cellThemeVal(c)
			return true
		}
		return false
	}
	if category == vsd.PageCategory {
		for _, sub := range [3]vsd.Category{vsd.LineCategory, vsd.FillCategory, vsd.TextCategory} {
			if r.styleWalk(sub, id, visit) {
				break
			}
		}
	} else {
		r.styleWalk(category, id, visit)
	}
	return tv, found
}

// cellThemeVal parses the formula of stored cell c as a THEMEVAL
// formula; a cell with no formula reports false.
func cellThemeVal(c sheet.Cell) (themeVal, bool) {
	if !c.HasF {
		return themeVal{}, false
	}
	return parseThemeVal(c.F)
}

// inheritedThemeVal evaluates THEMEVAL formula tv, inherited by s for
// the cell at k, in s's context: for a shape with No Theme (its
// ThemeIndex, ColorSchemeIndex or FontSchemeIndex 0) the default when
// tv has one (themeDefault); otherwise ThemeValue, when tv names no
// property or the cell's own (theme.PropOf), and fromTheme true. Any
// other property name is not derived.
func (r *Resolver) inheritedThemeVal(s *Shape, k sheet.Key, tv themeVal) (v string, fromTheme bool, err error) {
	none, err := r.noTheme(s)
	if err != nil {
		return "", false, err
	}
	if none && tv.hasDefault {
		if k.Section == vsd.SectionCharacter && k.Cell == vsd.CellCharFont {
			v, err := fontDefault(tv.def)
			return v, false, err
		}
		v, err := themeDefault(tv.def)
		return v, false, err
	}
	prop, ok := theme.PropOf(k.Section, k.Cell)
	if !ok {
		return "", false, fmt.Errorf("theme property of %s not derived", k.Cell)
	}
	if tv.name != "" && tv.name != string(prop) {
		return "", false, fmt.Errorf("THEMEVAL(%q) in a %s cell not derived", tv.name, k.Cell)
	}
	v, err = r.ThemeValue(s, k)
	if err != nil {
		return "", false, err
	}
	return v, true, nil
}

// noTheme reports whether s has No Theme: its effective ThemeIndex,
// ColorSchemeIndex or FontSchemeIndex is 0 (MS-VSDX 2.5.3.160). An
// index that cannot be derived is an error.
func (r *Resolver) noTheme(s *Shape) (bool, error) {
	for _, name := range [...]string{theme.CellThemeIndex, theme.CellColorScheme, theme.CellFontScheme} {
		v, err := r.themeIndex(s, name)
		if err != nil {
			return false, err
		}
		if v == 0 {
			return true, nil
		}
	}
	return false, nil
}

// themeDefault returns the value of THEMEVAL default def as Visio
// stores it: RGB(r,g,b) with integer components 0 to 255 as
// "#RRGGBB", and a number with an optional sign and unit (0.24PT,
// 0DT) in internal units (units.Split, units.Convert: inches for a
// length). Anything else is not derived.
func themeDefault(def string) (string, error) {
	if c, ok := rgbLiteral(def); ok {
		return c.Hex(), nil
	}
	num, neg := def, false
	if rest, ok := strings.CutPrefix(num, "-"); ok {
		num, neg = rest, true
	} else if rest, ok := strings.CutPrefix(num, "+"); ok {
		num = rest
	}
	if v, unit, ok := units.Split(num); ok {
		if v, ok := units.Convert(v, unit); ok {
			if neg {
				v = -v
			}
			return strconv.FormatFloat(v, 'g', -1, 64), nil
		}
	}
	return "", fmt.Errorf("THEMEVAL default %q not derived", def)
}

// fontDefault returns the face of THEMEVAL default def in a Character
// Font cell, which stores a face name: a string literal "Name" with no
// quote inside. A number is an index into the document's faces, which
// a vsdx FaceName does not number (doc.Document.FaceNames): the
// corpus's THEMEVAL("LatinFont",21) caches "Arial" as the second of
// four faces, so it is not derived.
func fontDefault(def string) (string, error) {
	if len(def) >= 2 && def[0] == '"' && def[len(def)-1] == '"' && !strings.Contains(def[1:len(def)-1], `"`) {
		return def[1 : len(def)-1], nil
	}
	return "", fmt.Errorf("THEMEVAL font default %q not derived", def)
}

// rgbLiteral parses s as RGB(r,g,b) with three integer literals from 0
// to 255.
func rgbLiteral(s string) (theme.RGB, bool) {
	in, ok := strings.CutPrefix(s, "RGB(")
	if !ok {
		return theme.RGB{}, false
	}
	in, ok = strings.CutSuffix(in, ")")
	if !ok {
		return theme.RGB{}, false
	}
	parts := strings.Split(in, ",")
	if len(parts) != 3 {
		return theme.RGB{}, false
	}
	var c theme.RGB
	for i, p := range parts {
		n, err := strconv.ParseUint(strings.TrimSpace(p), 10, 8)
		if err != nil {
			return theme.RGB{}, false
		}
		c[i] = uint8(n)
	}
	return c, true
}
