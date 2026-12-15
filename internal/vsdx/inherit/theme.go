package inherit

import (
	"fmt"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/theme"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Theme is the origin of a value read derives from the document's
// theme: the effective cell stores "Themed" and its THEMEVAL() was
// evaluated (docs/vsdx-design.md, Theme resolution).
const Theme Origin = "theme"

// ThemedNotDerived is the reason, and the prefix of the reason, of a
// value that stores "Themed" and that Effective could not evaluate.
const ThemedNotDerived = "themed value not derived"

// formulaThemeVal is the bare THEMEVAL() a Themed cell holds in the
// style named Theme (MS-VSDX 2.2.5.4.5).
const formulaThemeVal = "THEMEVAL()"

// styleConnector is the NameU of the style sheet that makes a shape a
// connector for its theme (MS-VSDX 2.2.7.4.9).
const styleConnector = "Connector"

// maxIndex is the largest stored theme index or quick style value;
// the cells are 16-bit (MS-VSDX 2.4.4.58).
const maxIndex = 65535

// Effective returns the effective cell at k for s, as Cell does, and
// when that cell stores "Themed" the value its THEMEVAL() evaluates to
// (theme.Value), in the cell's V with origin Theme. A Themed cell it
// cannot evaluate keeps V "Themed" and its origin, with the reason
// ("themed value not derived: ..."); reason is "" otherwise.
//
// A cell s inherits from its master shape or a style sheet (origin
// Master or Style) whose formula, or the formula its F="Inh" chain
// reaches, is a THEMEVAL formula is evaluated for s (inheritedThemeVal),
// since Visio evaluates an inherited formula in the inheriting shape
// and the cached V is the source sheet's own: a theme value has origin
// Theme, a default (THEMEVAL's second argument, for a shape with No
// Theme) keeps the cell's origin, and a value not derived reports V
// "Themed" with the reason, as a Themed cell does.
func (r *Resolver) Effective(s *Shape, k sheet.Key) (c sheet.Cell, o Origin, ok bool, reason string) {
	c, o, ok = r.Cell(s, k)
	if !ok {
		return c, o, ok, ""
	}
	if c.V != vsd.ValueThemed {
		if o != Master && o != Style {
			return c, o, ok, ""
		}
		tv, found := r.inheritedFormula(s, k)
		if !found {
			return c, o, ok, ""
		}
		v, fromTheme, err := r.inheritedThemeVal(s, k, tv)
		if err != nil {
			c.V = vsd.ValueThemed
			return c, o, ok, ThemedNotDerived + ": " + err.Error()
		}
		c.V = v
		if fromTheme {
			o = Theme
		}
		return c, o, ok, ""
	}
	v, err := r.themeValue(s, k, c)
	if err != nil {
		return c, o, ok, ThemedNotDerived + ": " + err.Error()
	}
	c.V = v
	return c, Theme, true, ""
}

// themeValue evaluates the Themed cell c at k of s: its formula must
// be the bare THEMEVAL() or F="Inh" over one (a Themed cell under any
// other formula is not derived), and k must name a property
// theme.PropOf knows.
func (r *Resolver) themeValue(s *Shape, k sheet.Key, c sheet.Cell) (string, error) {
	if _, ok := theme.PropOf(k.Section, k.Cell); !ok {
		return "", fmt.Errorf("theme property of %s not derived", k.Cell)
	}
	if err := r.themedFormula(s, k, c); err != nil {
		return "", err
	}
	return r.ThemeValue(s, k)
}

// ThemeValue evaluates the bare THEMEVAL() of the cell at k for s
// (theme.Value with s's theme index and quick style cells), whatever
// the cell stores: the value a Themed cell at k stands for. An error
// says why it is not derived.
func (r *Resolver) ThemeValue(s *Shape, k sheet.Key) (string, error) {
	if r == nil || r.doc == nil {
		return "", fmt.Errorf("no document")
	}
	prop, ok := theme.PropOf(k.Section, k.Cell)
	if !ok {
		return "", fmt.Errorf("theme property of %s not derived", k.Cell)
	}
	t, err := r.doc.Theme()
	if err != nil {
		return "", err
	}
	ctx := theme.Context{
		Index:     func(name string) (int, error) { return r.themeIndex(s, name) },
		Root:      func(theme.Prop) (string, error) { return r.rootValue(k) },
		Connector: r.isConnector(s),
	}
	return theme.Value(t, prop, ctx)
}

// themedFormula reports an error unless the Themed cell c at k holds
// the bare THEMEVAL(), or F="Inh" and the cell it inherits (the
// master's or the style chain's, found with s's own sheet left out)
// is Themed under THEMEVAL() or F="Inh" too. A style's Inh is taken
// as inherited from its parent chain, which ends at the style named
// Theme in the corpus (docs/vsdx-design.md, Theme resolution).
func (r *Resolver) themedFormula(s *Shape, k sheet.Key, c sheet.Cell) error {
	if c.HasF && c.F == formulaThemeVal {
		return nil
	}
	if !c.Inherited() {
		return fmt.Errorf("themed value with formula %q not derived", c.F)
	}
	if s == nil || s.Sheet == nil {
		return nil
	}
	below := *s
	below.Sheet = nil
	inh, _, ok := r.Cell(&below, k)
	if !ok {
		return fmt.Errorf("themed value inherits no cell")
	}
	if inh.V != vsd.ValueThemed {
		return fmt.Errorf("themed value inherits %q", inh.V)
	}
	if (inh.HasF && inh.F == formulaThemeVal) || inh.Inherited() {
		return nil
	}
	return fmt.Errorf("themed value with formula %q not derived", inh.F)
}

// themeIndex returns the effective integer of theme index or quick
// style cell name for s: the shape's sheet, its master shape's, then
// its three style chains, which must agree (the cells belong to no
// style category). A cell no sheet stores is 0 (MS-VSDX 2.2.5.3.3.1);
// 65534 is the page sheet's value of the cell (MS-VSDX 2.4.4.58).
func (r *Resolver) themeIndex(s *Shape, name string) (int, error) {
	v, err := r.indexCell(s, name)
	if err != nil || v != theme.PageIndex {
		return v, err
	}
	if gv, ok, err := groupIndexCell(s, name); err != nil || ok {
		return gv, err
	}
	if s == nil || s.Page == nil {
		return 0, fmt.Errorf("%s 65534: the page sheet is not known", name)
	}
	pv, err := r.indexCell(s.Page, name)
	if err != nil {
		return 0, fmt.Errorf("page sheet: %w", err)
	}
	if pv == theme.PageIndex {
		return 0, fmt.Errorf("page sheet %s 65534 not derived", name)
	}
	return pv, nil
}

// indexCell returns the stored integer of cell name for s without the
// page step: the shape's, the master shape's, or the value its style
// chains agree on, 0 when none stores it.
func (r *Resolver) indexCell(s *Shape, name string) (int, error) {
	k := sheet.ShapeCell(name)
	if c, _, ok := r.Cell(s, k); ok {
		return indexValue(name, c.V)
	}
	var master *Shape
	if ms, ok := r.MasterShape(s); ok {
		master = ms
	}
	found := false
	var v string
	for _, cat := range [3]vsd.Category{vsd.LineCategory, vsd.FillCategory, vsd.TextCategory} {
		id, ok := styleStart(s, master, cat)
		if !ok {
			continue
		}
		c, ok := r.styleCell(cat, id, k)
		if !ok {
			continue
		}
		if found && c.V != v {
			return 0, fmt.Errorf("%s differs between the line, fill and text style chains", name)
		}
		v, found = c.V, true
	}
	if !found {
		return 0, nil
	}
	return indexValue(name, v)
}

// groupIndexCell returns the value of theme index cell name that a
// 65534 of s stands for when s's shape element is inside a group: the
// value stored on the nearest enclosing group shape (a Shape ancestor
// in the tree) that stores the cell as other than 65534, and false
// when none does (the page sheet's value then applies). The evidence
// is the corpus's cached values (60489.vsdx and tika's copy): group
// 111 stores ThemeIndex, ColorSchemeIndex and FontSchemeIndex 40, its
// members store none and reach 65534 through style Theme, the page
// sheet stores none (0, No Theme), and their cached THEMEVAL values
// are the theme's (TestThemeCorpus). It reads the ancestors' own Cell
// children only, walking up the tree the tokenizer built.
func groupIndexCell(s *Shape, name string) (int, bool, error) {
	if s == nil || s.Sheet == nil || s.Sheet.Node == nil {
		return 0, false, nil
	}
	for p := s.Sheet.Node.Parent(); p != nil; p = p.Parent() {
		if p.Kind() != tree.ElementNode || p.Local() != vsd.ElemShape {
			continue
		}
		for c := p.FirstChild(); c != nil; c = c.NextSibling() {
			if c.Kind() != tree.ElementNode || c.Local() != vsd.ElemCell {
				continue
			}
			if n, _ := c.Attr("N"); n != name {
				continue
			}
			v, _ := c.Attr("V")
			iv, err := indexValue(name, v)
			if err != nil {
				return 0, false, fmt.Errorf("enclosing group: %w", err)
			}
			if iv != theme.PageIndex {
				return iv, true, nil
			}
			break
		}
	}
	return 0, false, nil
}

// indexValue parses stored value v of index cell name: an integer from
// 0 to 65535.
func indexValue(name, v string) (int, error) {
	n, ok := vsd.Number(v)
	if !ok || n != float64(int(n)) || n < 0 || n > maxIndex {
		return 0, fmt.Errorf("%s %q not derived", name, v)
	}
	return int(n), nil
}

// rootValue returns the root style sheet's (ID 0) value of the cell
// at k, the Character row 0's for a Character cell.
func (r *Resolver) rootValue(k sheet.Key) (string, error) {
	if k.Section == vsd.SectionCharacter {
		k.RowIX = 0
	}
	c, _, ok := r.Cell(nil, k)
	if !ok {
		return "", fmt.Errorf("%s not stored", k.Cell)
	}
	if c.V == vsd.ValueThemed {
		return "", fmt.Errorf("%s is themed", k.Cell)
	}
	return c.V, nil
}

// isConnector reports whether s inherits from the style sheet named
// Connector through any of its line, fill and text style chains
// (MS-VSDX 2.2.7.4.9).
func (r *Resolver) isConnector(s *Shape) bool {
	if r == nil || r.doc == nil || s == nil {
		return false
	}
	var master *Shape
	if ms, ok := r.MasterShape(s); ok {
		master = ms
	}
	for _, cat := range [3]vsd.Category{vsd.LineCategory, vsd.FillCategory, vsd.TextCategory} {
		id, ok := styleStart(s, master, cat)
		if !ok {
			continue
		}
		conn := false
		cur := id
		r.styleWalk(cat, id, func(*sheet.Sheet) bool {
			if ss, ok := r.doc.Styles[cur]; ok && ss != nil {
				if ss.NameU == styleConnector {
					conn = true
					return true
				}
				if parent, ok := styleParent(ss, cat); ok {
					cur = parent
				}
			}
			return false
		})
		if conn {
			return true
		}
	}
	return false
}

// PageShape builds the resolver shape of a PageSheet node (a page's or
// a master's): its indexed sheet and its LineStyle, FillStyle and
// TextStyle attributes as stored. A nil node gives an empty shape with
// no sheet.
func PageShape(node *tree.Node) *Shape {
	shape := &Shape{}
	if node == nil {
		return shape
	}
	shape.Sheet, _ = sheet.Index(node)
	for i, name := range [...]string{"LineStyle", "FillStyle", "TextStyle"} {
		if v, ok := node.Attr(name); ok {
			if u, ok := parseStyleID(v); ok {
				shape.Styles[i], shape.HasStyle[i] = u, true
			}
		}
	}
	return shape
}

// parseStyleID parses a stored style attribute: an unsigned 32-bit
// integer.
func parseStyleID(v string) (uint32, bool) {
	u, err := strconv.ParseUint(v, 10, 32)
	if err != nil {
		return 0, false
	}
	return uint32(u), true
}
