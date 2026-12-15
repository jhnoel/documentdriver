package integrity

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// styleCounts is what styles.xml says the sheets may index.
type styleCounts struct {
	cellXfs int // -1 unknown
	// dxfs is the number of dxfs entries (sml.Entries; 0 when the list
	// is absent), -1 when it is unknown: the part cannot be read, or the
	// list holds an mc:AlternateContent whose branches differ.
	dxfs int
}

// nonEmpty are the style lists Excel needs at least one entry in (dxfs may
// be empty: Excel writes it so).
var nonEmpty = map[string]bool{"fonts": true, "fills": true, "borders": true, "cellStyleXfs": true, "cellXfs": true, "numFmts": true}

// checkStyles reads styles.xml (a small part, as a tree) and checks the
// lists the gate cares about: the cellXfs count, the ids each xf holds
// against the lists they index, and the counts and emptiness of lists.
func (c *checker) checkStyles(name string) styleCounts {
	out := styleCounts{cellXfs: -1, dxfs: -1}
	doc := c.tree(name)
	if doc == nil {
		return out
	}
	root := doc.Root()
	if root == nil || !root.Is(sml.NSMain, "styleSheet") {
		c.f.add(StylesMissing, name, "root", "root is not styleSheet")
		return out
	}
	// list returns the list element local and its entries
	// (sml.Entries of members named member: an mc:AlternateContent is
	// its Fallback's members; nil entries and k -1 when the list is
	// absent), checking its count and emptiness. When its entries
	// cannot be indexed, k is -1 and neither is checked.
	list := func(local, member string) (*tree.Node, []*tree.Node, int) {
		n := root.Child(sml.NSMain, local)
		if n == nil {
			return nil, nil, -1
		}
		entries, ok := sml.Entries(n, member)
		if !ok {
			return n, entries, -1
		}
		k := len(entries)
		if v, ok := n.Attr("count"); ok {
			if cnt, ok := sml.ParseIndex(v); !ok || cnt != k {
				c.f.add(StylesCount, name, local, local+" count "+v+", "+strconv.Itoa(k)+" entries")
			}
		}
		if k == 0 && nonEmpty[local] {
			c.f.add(StylesEmpty, name, local, local+" has no entries")
		}
		return n, entries, k
	}
	_, _, nFonts := list("fonts", "font")
	_, _, nFills := list("fills", "fill")
	_, _, nBorders := list("borders", "border")
	_, _, nStyleXfs := list("cellStyleXfs", "xf")
	xfs, xfEntries, nXfs := list("cellXfs", "xf")
	_, numFmts, _ := list("numFmts", "numFmt")
	list("cellStyles", "cellStyle")
	if dxfs, _, k := list("dxfs", "dxf"); dxfs == nil {
		out.dxfs = 0
	} else {
		out.dxfs = k
	}
	if xfs == nil {
		c.f.add(StylesMissing, name, "cellXfs", "no cellXfs")
		return out
	}
	out.cellXfs = nXfs
	custom := map[int]bool{}
	for _, e := range numFmts {
		if id, ok := sml.ParseIndex(attr(e, "numFmtId")); ok {
			custom[id] = true
		}
	}
	for _, xf := range xfEntries {
		ref := func(attrName string, limit int, key string) {
			v, ok := xf.Attr(attrName)
			if !ok {
				return
			}
			id, ok := sml.ParseIndex(v)
			if !ok || limit >= 0 && id >= limit {
				c.f.add(StylesRange, name, key, "cellXfs xf has "+attrName+"="+v+", the list has "+strconv.Itoa(limit))
			}
		}
		ref("fontId", nFonts, "fontId")
		ref("fillId", nFills, "fillId")
		ref("borderId", nBorders, "borderId")
		ref("xfId", nStyleXfs, "xfId")
		if v, ok := xf.Attr("numFmtId"); ok {
			id, ok := sml.ParseIndex(v)
			if !ok || id >= 164 && !custom[id] {
				c.f.add(StylesRange, name, "numFmtId", "cellXfs xf has numFmtId="+v+" with no numFmt")
			}
		}
	}
	return out
}
