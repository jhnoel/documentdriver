package edit

import (
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/xlsx/cellfmt"
)

// The border kernel (range.format border): pure, over the style table.

// edgeNames are a border's four edges in CT_Border order, as
// transitional files write them; Strict files write start and end for
// left and right (strictEdges).
var (
	edgeNames   = []string{"left", "right", "top", "bottom"}
	strictEdges = []string{"start", "end", "top", "bottom"}
)

// formatBorder plans xf's border with every edge set to f.Border (a
// ST_BorderStyle value; "none" writes empty edges, Excel's form of no
// border) in f.BorderColor (RRGGBB, or the automatic colour Excel
// writes as indexed 64 when nil), and updates e and p. The base border
// keeps its attributes and its diagonal, vertical and horizontal
// children; its edges are replaced, named start and end when the base
// names them so, or names neither and the part is Strict. A workbook
// with no borders gets its first one.
func formatBorder(t StyleTable, e *styleElement, p *StylePlan, f CellFormat) error {
	if err := schema.CheckAttr("x:CT_BorderPr", "style", *f.Border); err != nil {
		return err
	}
	base := "<border/>"
	if s, ok := e.get("borderId"); ok {
		id, err := strconv.Atoi(s)
		if err != nil || id < 0 || id >= len(t.Borders) && len(t.Borders) > 0 {
			return fmt.Errorf("border index %s out of range", s)
		}
		if id < len(t.Borders) {
			base = t.Borders[id]
		}
	} else if len(t.Borders) > 0 {
		base = t.Borders[0]
	}
	border, err := parseStyle(base)
	if err != nil {
		return err
	}
	children, err := cellfmt.Children(border.inner)
	if err != nil {
		return err
	}
	// The base's own edge names win; a base that names none gets the
	// names of the part's namespace (Excel writes start and end in
	// Strict files; Office 2010's Strict files write left and right,
	// which this keeps when the base has them).
	names := edgeNames
	named := false
	var rest strings.Builder
	for _, c := range children {
		switch n := cellfmt.ChildName(c); {
		case n == "start" || n == "end":
			names, named = strictEdges, true
		case n == "left" || n == "right":
			named = true
		case slices.Contains(edgeNames, n):
		default:
			rest.WriteString(c)
		}
	}
	if !named && t.Strict {
		names = strictEdges
	}
	// A border with nothing past its edges gets <diagonal/>, as Excel
	// writes every border.
	edges, err := borderEdges(names, *f.Border, f.BorderColor, rest.Len() == 0)
	if err != nil {
		return err
	}
	border.inner = edges + rest.String()
	result, err := border.text()
	if err != nil {
		return err
	}
	id := internStyle(t.Borders, result)
	if id == len(t.Borders) {
		p.NewBorder = result
	}
	e.set("borderId", strconv.Itoa(id))
	e.set("applyBorder", "1")
	return nil
}

// borderEdges writes the four edges named names with style (empty
// elements for none) in color (RRGGBB) or the automatic colour, then an
// empty diagonal when diagonal is set.
func borderEdges(names []string, style string, color *string, diagonal bool) (string, error) {
	var w splice.Writer
	for _, n := range names {
		w.Start(n)
		if style != "none" {
			w.Attr("style", style)
			w.Start("color")
			if color != nil {
				w.Attr("rgb", "FF"+strings.ToUpper(*color))
			} else {
				w.Attr("indexed", "64")
			}
			w.End()
		}
		w.End()
	}
	if diagonal {
		w.Start("diagonal")
		w.End()
	}
	return w.String()
}
