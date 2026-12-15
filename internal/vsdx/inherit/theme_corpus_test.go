package inherit

import (
	"math"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/theme"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// themeCachedFormula matches a THEMEVAL formula a cell caches a value
// for: the property name (empty for the bare form) and Arg2.
var themeCachedFormula = regexp.MustCompile(`^THEMEVAL\((?:"(\w+)")?(?:,(.*))?\)$`)

// themeExplained lists the corpus cells whose cached value disagrees
// with ThemeValue, with the reason. Each is file, " s", shape ID, " ",
// cell (a Character cell as Char.<name>).
var themeExplained = map[string]string{
	// qs-box.vsdx is blue-box.vsdx with eight QuickStyle cells
	// inserted into shape 75 by hand (diff of the two page parts);
	// Visio never recomputed the cached values, which are
	// blue-box's.
	"repos/libvisio/src/test/data/qs-box.vsdx s75 LineWeight": "stale cache: QuickStyle cells added by hand",
	"repos/libvisio/src/test/data/qs-box.vsdx s75 Char.Color": "stale cache: QuickStyle cells added by hand",
}

// themeCounts are one file's tally: cells whose cached value agrees
// with ThemeValue, disagrees (unexplained, explained) or that
// ThemeValue leaves underived, by property; and the explained cells
// met.
type themeCounts struct {
	agree, disagree, explained, unresolved map[string]int
	seen                                   []string
}

// TestThemeCorpus checks ThemeValue against Visio's own results: for
// every shape of every page and master of every VSDX_CORPUS drawing,
// every FillForegnd, LineColor, LineWeight, LinePattern, FillPattern
// and Character Color and Font cell that caches a value (V not
// Themed) for a theme formula of its own property, THEMEVAL() or
// THEMEVAL("<property>"[,Arg2]) stored on the shape, or F="Inh" over a
// Themed cell or over a cell with such a formula, is evaluated with ThemeValue in the shape's context
// (page sheet included) and compared with the cached V. A formula with
// Arg2 is skipped when the shape has no theme (the value is Arg2, not
// the theme's). Agreement is counted; a disagreement fails unless
// themeExplained lists it; an underived value is counted with its
// reason. Visio is not available: the cached values are the only
// ground truth. It skips without VSDX_CORPUS.
func TestThemeCorpus(t *testing.T) {
	dir := os.Getenv("VSDX_CORPUS")
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	var paths []string
	err := filepath.WalkDir(dir, func(p string, e os.DirEntry, err error) error {
		if err == nil && !e.IsDir() && slices.Contains([]string{".vsdx", ".vsdm", ".vstx", ".vstm", ".vssx", ".vssm"}, strings.ToLower(filepath.Ext(p))) {
			paths = append(paths, p)
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	slices.Sort(paths)
	files := corpustest.Files(paths, dir)
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, c *themeCounts) {
		*c = themeCounts{agree: map[string]int{}, disagree: map[string]int{}, explained: map[string]int{}, unresolved: map[string]int{}}
		pkg, err := opc.Open(f.Path)
		if err != nil {
			return
		}
		defer func() {
			if err := pkg.Close(); err != nil {
				t.Errorf("close: %v", err)
			}
		}()
		d, err := doc.Open(pkg)
		if err != nil {
			return
		}
		r := New(d)
		for i := range d.Pages {
			e := &d.Pages[i]
			contents, err := d.PageContents(e)
			if err != nil || contents.Root() == nil {
				continue
			}
			themeCheckContents(t, r, f.Name, contents.Root(), e.PageSheet, c)
		}
		for i := range d.Masters {
			m := &d.Masters[i]
			contents, err := d.MasterContents(m.ID)
			if err != nil || contents.Root() == nil {
				continue
			}
			themeCheckContents(t, r, f.Name, contents.Root(), m.PageSheet, c)
		}
	})
	agree, disagree, explained, unresolved := map[string]int{}, map[string]int{}, map[string]int{}, map[string]int{}
	seen := map[string]bool{}
	for _, x := range res {
		for k, n := range x.Value.agree {
			agree[k] += n
		}
		for k, n := range x.Value.disagree {
			disagree[k] += n
		}
		for k, n := range x.Value.explained {
			explained[k] += n
		}
		for k, n := range x.Value.unresolved {
			unresolved[k] += n
		}
		for _, k := range x.Value.seen {
			seen[k] = true
		}
	}
	t.Logf("agree %v", agree)
	t.Logf("disagree (unexplained) %v", disagree)
	t.Logf("disagree (explained) %v", explained)
	t.Logf("unresolved %v", unresolved)
	if !corpustest.Sharded() {
		for k := range themeExplained {
			if !seen[k] {
				t.Errorf("themeExplained lists %s, which no longer disagrees (or is not in the corpus): remove it", k)
			}
		}
	}
}

// themeCheckContents checks every shape under root (a page's or
// master's contents) whose page sheet is pageSheet, as
// TestThemeCorpus describes.
func themeCheckContents(t *testing.T, r *Resolver, file string, root, pageSheet *tree.Node, c *themeCounts) {
	shapes := shapesChild(root)
	if shapes == nil {
		return
	}
	var page *Shape
	if pageSheet != nil {
		page = PageShape(pageSheet)
	}
	stack := pushShapeFrames(nil, shapes, 0, false)
	for len(stack) > 0 {
		fr := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		sh, id, hasID := shapeOfNode(fr.node, fr.master, fr.hasMaster)
		sh.Page = page
		if nested := shapesChild(fr.node); nested != nil {
			stack = pushShapeFrames(stack, nested, sh.Master, sh.HasMaster)
		}
		if !hasID || sh.Sheet == nil {
			continue
		}
		keys := []sheet.Key{
			sheet.ShapeCell(vsd.CellFillForegnd), sheet.ShapeCell(vsd.CellLineColor), sheet.ShapeCell(vsd.CellLineWeight),
			sheet.ShapeCell(vsd.CellLinePattern), sheet.ShapeCell(vsd.CellFillPattern),
		}
		for _, row := range sh.Sheet.Rows(vsd.SectionCharacter) {
			keys = append(keys, row.WithCell(vsd.CellCharColor), row.WithCell(vsd.CellCharFont))
		}
		for _, k := range keys {
			themeCheckCell(t, r, sh, k, file+" s"+strconv.FormatUint(uint64(id), 10), c)
		}
	}
}

// themeCheckCell checks one cell k of sh named at (file and shape) as
// TestThemeCorpus describes, counting it in c.
func themeCheckCell(t *testing.T, r *Resolver, sh *Shape, k sheet.Key, at string, c *themeCounts) {
	cell, ok := sh.Sheet.Cell(k)
	if !ok || cell.V == vsd.ValueThemed || cell.V == "" {
		return
	}
	prop, ok := theme.PropOf(k.Section, k.Cell)
	if !ok {
		return
	}
	f := cell.F
	if cell.Inherited() {
		below := *sh
		below.Sheet = nil
		inh, _, ok := r.Cell(&below, k)
		switch {
		case !ok:
			return
		case inh.V == vsd.ValueThemed:
			f = "THEMEVAL()"
		default:
			f = inh.F
		}
	}
	m := themeCachedFormula.FindStringSubmatch(f)
	if m == nil || (m[1] != "" && theme.Prop(m[1]) != prop) {
		return
	}
	if m[2] != "" && themeNoTheme(r, sh) {
		return
	}
	name := k.Cell
	if k.Section == vsd.SectionCharacter {
		name = "Char." + k.Cell
	}
	key := at + " " + name
	got, err := r.ThemeValue(sh, k)
	if err != nil {
		c.unresolved[string(prop)+": "+err.Error()]++
		return
	}
	if themeSame(got, cell.V) {
		c.agree[string(prop)]++
		return
	}
	if why, ok := themeExplained[key]; ok {
		c.explained[string(prop)]++
		c.seen = append(c.seen, key)
		t.Logf("%s: ThemeValue %q, cached %q: explained: %s", key, got, cell.V, why)
		return
	}
	c.disagree[string(prop)]++
	t.Errorf("%s: ThemeValue %q, cached %q (F=%q)", key, got, cell.V, cell.F)
}

// themeNoTheme reports whether sh's ThemeIndex, ColorSchemeIndex or
// FontSchemeIndex is 0 (or not derived), where THEMEVAL returns its
// Arg2.
func themeNoTheme(r *Resolver, sh *Shape) bool {
	for _, n := range []string{theme.CellThemeIndex, theme.CellColorScheme, theme.CellFontScheme} {
		if v, err := r.themeIndex(sh, n); err != nil || v == 0 {
			return true
		}
	}
	return false
}

// themeSame reports whether ThemeValue's got equals cached V want:
// colours case-insensitively, numbers to 1e-12 relative, faces
// exactly.
func themeSame(got, want string) bool {
	if strings.HasPrefix(want, "#") {
		return strings.EqualFold(got, want)
	}
	g, err1 := strconv.ParseFloat(got, 64)
	w, err2 := strconv.ParseFloat(want, 64)
	if err1 == nil && err2 == nil {
		return math.Abs(g-w) <= 1e-12*math.Max(1, math.Abs(w))
	}
	return got == want
}
