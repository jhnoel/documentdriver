package ops

import (
	"errors"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// What table.add and table.delete read besides the tables themselves:
// the workbook's table style names.

const (
	// tableContentType is a table part's content type.
	tableContentType = ctypes.CTSpreadsheetmlTable
	// pivotTableRel is a sheet's relationship to a pivot table part.
	pivotTableRel = ctypes.RelPivotTable
)

// errNoLocation is a pivot table part without a location@ref the tool
// can parse.
var errNoLocation = errors.New("the pivot table has no location the tool can read")

// tableStyleNames returns the table style names a new table may take,
// in order, and the workbook's default (tableStyles@defaultTableStyle,
// "" when its styles part names none): the default, the styles part's
// own tableStyle names, and the tableStyleInfo names of the workbook's
// table parts (book.styles). The tool holds no list of Excel's built-in
// styles (they are not in the repository's schemas), so a built-in
// style is accepted only where the workbook already names it. A styles
// part that does not parse is unreadable_target at style.
func tableStyleNames(env *Env, book bookTables) (allowed []string, def string, err error) {
	add := func(n string) {
		if n != "" && !slices.ContainsFunc(allowed, func(a string) bool { return strings.EqualFold(a, n) }) {
			allowed = append(allowed, n)
		}
	}
	part, err := stylesPart(env)
	if err != nil {
		return nil, "", err
	}
	if part != "" {
		doc, err := env.WS.SmallTree(part)
		if err != nil || doc.Root() == nil {
			return nil, "", &Rejection{Code: cli.CodeUnreadableTarget, Field: "style", Msg: "the styles part cannot be read, so its table styles are unknown", Detail: part}
		}
		root := doc.Root()
		if ts := root.Child(root.Space(), "tableStyles"); ts != nil {
			def, _ = ts.Attr("defaultTableStyle")
			add(def)
			for e := range ts.ElementsSeq() {
				if e.Is(root.Space(), "tableStyle") {
					n, _ := e.Attr("name")
					add(n)
				}
			}
		}
	}
	for _, p := range slices.Sorted(maps.Keys(book.styles)) {
		add(book.styles[p])
	}
	return allowed, def, nil
}

// stylesPart returns the workbook's styles part ("" when it has none).
func stylesPart(env *Env) (string, error) {
	pkg := env.WS.Package()
	rels, err := pkg.Rels(env.WS.WorkbookPart())
	if err != nil {
		return "", err
	}
	for _, r := range rels.All() {
		if r.External() || !ctypes.Is(r.Type, ctypes.RelStyles) {
			continue
		}
		p, err := rels.TargetPart(r)
		if err == nil && pkg.Has(p) {
			return p, nil
		}
	}
	return "", nil
}
