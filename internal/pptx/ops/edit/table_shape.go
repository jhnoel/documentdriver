package edit

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// Errors of the table shape edits (Workspace.InsertLines and
// DeleteLines).
var (
	// ErrMergeCut: deleting the rows or columns would remove the cell
	// that holds a merged region while the region reaches past them, so
	// what the remaining part shows is not determined.
	ErrMergeCut = errors.New("the change cuts a merged cell")
	// ErrLastLine: a table keeps at least one row and one column.
	ErrLastLine = errors.New("a table keeps at least one row and one column")
)

// Line is a table's row or column axis.
type Line int

// The two axes of a table.
const (
	Rows Line = iota
	Columns
)

// String returns "row" or "column".
func (l Line) String() string {
	if l == Columns {
		return "column"
	}
	return "row"
}

// maxEMU is the largest ST_PositiveCoordinate, the frame's a:ext cx and
// cy, and the largest ST_Coordinate (a:ST_CoordinateUnqualified), a row's
// height or a column's width; minCoord is the smallest ST_Coordinate
// (internal/ooxml/schema, dml_table.go).
const (
	maxEMU   = 27273042316900
	minCoord = -27273042329600
)

// SizeError is a table size outside the range its schema type allows:
// a stored row height, column width or frame size (Stored, wrapped in
// ErrTableUnreadable: the table cannot be edited along that axis), or
// the frame size an edit would write. Sizes are EMU; Describe words the
// error in a plan's units.
type SizeError struct {
	What     string  // "column 2's width", "the table's height"
	EMU      float64 // the size, exact up to float64 when it overflows int64
	Min, Max float64
	Stored   bool
}

// Error describes the error in EMU.
func (e *SizeError) Error() string {
	return e.Describe(func(v float64) string { return strconv.FormatFloat(v, 'f', -1, 64) + " EMU" })
}

// Describe words the error with length formatting each size in a
// plan's units.
func (e *SizeError) Describe(length func(float64) string) string {
	if e.Stored {
		return fmt.Sprintf("%s is %s, outside the %s to %s the schema allows", e.What, length(e.EMU), length(e.Min), length(e.Max))
	}
	return fmt.Sprintf("%s would be %s, outside the %s to %s a table frame holds", e.What, length(e.EMU), length(e.Min), length(e.Max))
}

// extent returns "width" for columns, "height" for rows.
func extent(l Line) string {
	if l == Columns {
		return "width"
	}
	return "height"
}

// checkSizes refuses an edit along l of a branch whose stored sizes
// along l leave their schema range: a row height or column width
// outside ST_Coordinate, or a frame size outside ST_PositiveCoordinate
// (ErrTableUnreadable with a *SizeError).
func checkSizes(b *tableBranch, l Line) error {
	cur, sizes := b.cy, b.grid.Rows
	if l == Columns {
		cur, sizes = b.cx, b.grid.Cols
	}
	if cur < 0 || cur > maxEMU {
		return fmt.Errorf("%w: %w", ErrTableUnreadable, &SizeError{What: "the frame's " + extent(l), EMU: float64(cur), Max: maxEMU, Stored: true})
	}
	for i, v := range sizes {
		if v < minCoord || v > maxEMU {
			return fmt.Errorf("%w: %w", ErrTableUnreadable, &SizeError{What: fmt.Sprintf("%s %d's %s", l, i+1, extent(l)), EMU: float64(v), Min: minCoord, Max: maxEMU, Stored: true})
		}
	}
	return nil
}

// tableBranch is one mc:AlternateContent branch of a table frame, read
// before an edit: the frame, its a:tbl, the grid, the frame's a:ext and
// its size.
type tableBranch struct {
	frame, tbl, ext *tree.Node
	grid            derive.Table
	rows, cols      []*tree.Node // the a:tr and a:gridCol elements, in order
	cx, cy          derive.EMU
}

// tableBranches resolves the table frame at ref in every branch and
// reads each branch's grid. Every part of the grid (widths, heights,
// cells) and the frame's size must be readable, since an edit changes
// them all: ErrTableUnreadable otherwise. ErrNoObject for an object that
// is not a table.
func (w *Workspace) tableBranches(ref Ref) ([]tableBranch, []*tree.Node, error) {
	e, err := w.find(ref.part, ref.id, ref.ord)
	if err != nil {
		return nil, nil, err
	}
	br, err := counterparts(e)
	if err != nil {
		return nil, nil, err
	}
	out := make([]tableBranch, 0, len(br))
	for _, b := range br {
		if !derive.Is(b, derive.PML, "graphicFrame") {
			return nil, nil, fmt.Errorf("%w: the object is not a table, so it has no rows or columns", ErrNoObject)
		}
		tbl, isTable := derive.TableElem(b)
		switch {
		case !isTable:
			return nil, nil, fmt.Errorf("%w: the object is not a table, so it has no rows or columns", ErrNoObject)
		case tbl == nil:
			return nil, nil, fmt.Errorf("%w: the frame has no a:tbl", ErrTableUnreadable)
		}
		tb := tableBranch{frame: b, tbl: tbl, grid: derive.ReadTable(tbl)}
		for _, perr := range []error{tb.grid.CellsErr, tb.grid.ColsErr, tb.grid.RowsErr} {
			if perr != nil {
				return nil, nil, fmt.Errorf("%w: %w", ErrTableUnreadable, perr)
			}
		}
		tb.ext = derive.Path(b, derive.PML, "xfrm")
		tb.ext = derive.Child(tb.ext, derive.DML, "ext")
		var errX, errY error
		tb.cx, errX = derive.AttrEMU(tb.ext, "cx")
		tb.cy, errY = derive.AttrEMU(tb.ext, "cy")
		if err := errors.Join(errX, errY); err != nil {
			return nil, nil, fmt.Errorf("%w: the frame's size: %w", ErrTableUnreadable, err)
		}
		for c := range tbl.ElementsSeq() {
			if derive.Is(c, derive.DML, "tr") {
				tb.rows = append(tb.rows, c)
			}
		}
		for c := range derive.Child(tbl, derive.DML, "tblGrid").ElementsSeq() {
			if derive.Is(c, derive.DML, "gridCol") {
				tb.cols = append(tb.cols, c)
			}
		}
		out = append(out, tb)
	}
	return out, br, nil
}

// count returns the number of rows or columns of the branch.
func (b *tableBranch) count(l Line) int {
	if l == Columns {
		return len(b.cols)
	}
	return len(b.rows)
}

// span returns a cell's span along l: rowSpan for rows, gridSpan for
// columns.
func span(c derive.TableCell, l Line) int {
	if l == Columns {
		return c.GridSpan
	}
	return c.RowSpan
}

// spanAttr is the attribute holding a cell's span along l.
func spanAttr(l Line) string {
	if l == Columns {
		return "gridSpan"
	}
	return "rowSpan"
}

// anchor is a cell that holds a merged region along an axis: its
// position (0-based, along the axis and across it) and its spans.
type anchor struct {
	cell        derive.TableCell
	along, over int // index along the axis edited, and across it
	span, cross int // span along the axis, span across it
}

// anchors returns the cells of g that span more than one line along l
// (and are not themselves merged away).
func anchors(g derive.Table, l Line) []anchor {
	return slices.DeleteFunc(spanning(g, l), func(a anchor) bool { return a.cell.Merged() })
}

// spanning returns every cell of g whose span along l is above 1, the
// merged-away ones included: PowerPoint and Google Slides repeat a
// block's gridSpan on the first cell of each row it covers (beside
// vMerge) and its rowSpan on the first cell of each column (beside
// hMerge), and an edit along l changes those as it changes the anchor's.
func spanning(g derive.Table, l Line) []anchor {
	var out []anchor
	for r, row := range g.Cells {
		for c, cell := range row {
			if span(cell, l) < 2 {
				continue
			}
			a := anchor{cell: cell, along: r, over: c, span: cell.RowSpan, cross: cell.GridSpan}
			if l == Columns {
				a.along, a.over, a.span, a.cross = c, r, cell.GridSpan, cell.RowSpan
			}
			out = append(out, a)
		}
	}
	return out
}

// LineIDs gives the fresh a16:rowId and a16:colId values of an edit: a
// 32-bit value for a key, the same value for the same key within a
// transaction (derived from the transaction's ids.Source). InsertLines
// keys each value by the table, the axis, the new line's place among
// the lines inserted and an attempt number, so that the ids a table
// gets do not depend on what other operations of the plan minted.
type LineIDs func(key string) uint32

// InsertLines inserts count empty rows (or columns) into the table frame
// at ref, before or after line at (1-based), in every branch, and
// declares the frame as the plan's target.
//
// Each new row copies row at's a:tr (its height and attributes, every
// cell's a:tcPr) and each new column copies, in every row, the cell in
// column at, with the a:gridCol's width; every new cell's text body
// keeps its a:bodyPr, a:lstStyle and its first paragraph's a:pPr and
// a:endParaRPr and loses all text (a cell without one gets an empty
// a:txBody). New cells lose their spans and merge flags, except where
// the insertion falls strictly inside a merged region: the anchor's span
// grows by count, with the copies of it the block's merged cells repeat,
// and the new cells it covers are merged into it (vMerge, hMerge) and
// repeat its span across the axis where the block's cells do. The frame's a:ext grows by the new lines' size. A copied
// a16:rowId or a16:colId gets a new value from ids, unique in the table
// (unusedID).
func (w *Workspace) InsertLines(ref Ref, l Line, at, count int, after bool, ids LineIDs) error {
	brs, frames, err := w.tableBranches(ref)
	if err != nil {
		return err
	}
	for bi := range brs {
		b := &brs[bi]
		if at < 1 || at > b.count(l) {
			return fmt.Errorf("%w: the table has %d %ss; there is no %s %d", ErrNoObject, b.count(l), l, l, at)
		}
		if err := checkSizes(b, l); err != nil {
			return err
		}
	}
	h := w.core.Target(ref.part, ref.String(), frames)
	// One set of fresh ids for every branch, so that the branches stay
	// alike, unused in all of them.
	used := map[uint32]bool{}
	for bi := range brs {
		usedLineIDs(&brs[bi], used)
	}
	var fresh []uint32
	for bi := range brs {
		b := &brs[bi]
		k := 0
		next := func() (uint32, error) {
			if k < len(fresh) {
				k++
				return fresh[k-1], nil
			}
			v := unusedID(used, func(attempt int) uint32 {
				return ids(fmt.Sprintf("%s/%s/%d/%d", ref, l, len(fresh), attempt))
			})
			used[v] = true
			fresh = append(fresh, v)
			k++
			return v, nil
		}
		if err := w.insertBranch(h, ref.part, b, l, at-1, count, after, next); err != nil {
			return err
		}
	}
	return nil
}

// unusedID returns the first of candidate(0), candidate(1), ... that
// used does not hold. Earlier operations of the plan probed the same keys
// (a key names the table, the axis and the new line's place, not the
// operation, so that an operation's ids depend only on the table it
// edits), so the probe runs past every id the table holds; should the
// hashed candidates all be taken, the first unused value after the last
// one is returned, which exists while the table holds fewer than 2^32
// ids.
func unusedID(used map[uint32]bool, candidate func(attempt int) uint32) uint32 {
	var v uint32
	for attempt := range len(used) + 64 {
		if v = candidate(attempt); !used[v] {
			return v
		}
	}
	for used[v] {
		v++
	}
	return v
}

// insertBranch is InsertLines on one branch; at is 0-based.
func (w *Workspace) insertBranch(h *core.Handle, part string, b *tableBranch, l Line, at, count int, after bool, next func() (uint32, error)) error {
	p := at // the boundary the new lines go in: before line p
	if after {
		p++
	}
	// Regions the insertion falls strictly inside grow; the new cells in
	// their columns (rows) are merged into them.
	crossed := map[int]covered{} // index across the axis -> what a new cell states
	for _, a := range spanning(b.grid, l) {
		if a.along < p && p < a.along+a.span {
			if err := h.SetNodeAttr(a.cell.Elem, spanAttr(l), strconv.Itoa(a.span+count)); err != nil {
				return err
			}
			if a.cell.Merged() {
				continue // the block's anchor marks the new cells
			}
			for o := a.over; o < a.over+a.cross; o++ {
				crossed[o] = coveredCell(l, o == a.over, a.cross)
			}
		}
	}
	var size derive.EMU
	if l == Rows {
		size = b.grid.Rows[at]
		tmpl := b.rows[at]
		pos := core.Before(tmpl)
		if after {
			pos = core.JustAfter(tmpl)
		}
		for range count {
			cp, err := w.core.Copy(tmpl)
			if err != nil {
				return err
			}
			if err := w.core.Insert(part, pos, cp, nil); err != nil {
				return err
			}
			pos = core.JustAfter(cp)
			if err := w.freshID(h, cp, "rowId", next); err != nil {
				return err
			}
			c := 0
			for tc := range cp.ElementsSeq() {
				if !derive.Is(tc, derive.DML, "tc") {
					continue
				}
				if err := w.emptyCell(h, part, tc, crossed[c]); err != nil {
					return err
				}
				c++
			}
		}
	} else {
		size = b.grid.Cols[at]
		tmpl := b.cols[at]
		pos := core.Before(tmpl)
		if after {
			pos = core.JustAfter(tmpl)
		}
		for range count {
			cp, err := w.core.Copy(tmpl)
			if err != nil {
				return err
			}
			if err := w.core.Insert(part, pos, cp, nil); err != nil {
				return err
			}
			pos = core.JustAfter(cp)
			if err := w.freshID(h, cp, "colId", next); err != nil {
				return err
			}
		}
		for r, row := range b.grid.Cells {
			tmpl := row[at].Elem
			pos := core.Before(tmpl)
			if after {
				pos = core.JustAfter(tmpl)
			}
			in := crossed[r]
			for range count {
				cp, err := w.core.Copy(tmpl)
				if err != nil {
					return err
				}
				if err := w.core.Insert(part, pos, cp, nil); err != nil {
					return err
				}
				pos = core.JustAfter(cp)
				if err := w.emptyCell(h, part, cp, in); err != nil {
					return err
				}
			}
		}
	}
	return resize(h, b, l, grown(b, l, size, count))
}

// covered is what a new cell inside a merged region states: its merge
// flags, and in span the value of its spanning attribute, for a cell that
// repeats the region's span across the axis edited ("" for none). The
// zero value is a cell outside every region.
type covered struct {
	hMerge, vMerge bool
	attr, span     string
}

// coveredCell returns what a new cell inside a region along l states, as
// PowerPoint writes a block's covered cells: the first across the axis
// is merged along l only and repeats cross, the region's span across the
// axis, when it is above 1; the others are merged both ways.
func coveredCell(l Line, first bool, cross int) covered {
	c := covered{hMerge: l == Columns || !first, vMerge: l == Rows || !first}
	if first && cross > 1 {
		across := Columns
		if l == Columns {
			across = Rows
		}
		c.attr, c.span = spanAttr(across), strconv.Itoa(cross)
	}
	return c
}

// grown returns the frame's size along l once count new lines of size
// each are added. Sizes are float64: checkSizes bounds the stored ones,
// so the sum is exact wherever it is in range.
func grown(b *tableBranch, l Line, size derive.EMU, count int) float64 {
	cur := b.cy
	if l == Columns {
		cur = b.cx
	}
	return float64(cur) + float64(size)*float64(count)
}

// resize sets the frame's a:ext along l to v, refusing a size outside
// ST_PositiveCoordinate (a *SizeError).
func resize(h *core.Handle, b *tableBranch, l Line, v float64) error {
	attr := "cy"
	if l == Columns {
		attr = "cx"
	}
	if v < 0 || v > maxEMU {
		return &SizeError{What: "the table's " + extent(l), EMU: v, Max: maxEMU}
	}
	return h.SetNodeAttr(b.ext, attr, strconv.FormatInt(int64(v), 10))
}

// usedLineIDs adds the a16:rowId and a16:colId values the branch holds
// to used.
func usedLineIDs(b *tableBranch, used map[uint32]bool) {
	for _, list := range [][]*tree.Node{b.rows, b.cols} {
		for _, e := range list {
			if id := lineID(e); id != nil {
				if s, ok := id.Attr("val"); ok {
					if v, err := strconv.ParseUint(s, 10, 32); err == nil {
						used[uint32(v)] = true
					}
				}
			}
		}
	}
}

// lineID returns the a16:rowId or a16:colId of a row or grid column
// (in its a:extLst), or nil.
func lineID(e *tree.Node) *tree.Node {
	lst := derive.Child(e, derive.DML, "extLst")
	if lst == nil {
		return nil
	}
	for ext := range lst.ElementsSeq() {
		for c := range ext.ElementsSeq() {
			if derive.Is(c, derive.A16, "rowId") || derive.Is(c, derive.A16, "colId") {
				return c
			}
		}
	}
	return nil
}

// freshID gives the copied row or grid column e a new a16 id (local
// rowId or colId), when it has one.
func (w *Workspace) freshID(h *core.Handle, e *tree.Node, local string, next func() (uint32, error)) error {
	id := lineID(e)
	if id == nil || id.Local() != local {
		return nil
	}
	v, err := next()
	if err != nil {
		return err
	}
	return h.SetNodeAttr(id, "val", strconv.FormatUint(uint64(v), 10))
}

// emptyCell makes the new cell tc empty: no spans or merge flags but
// those of in, the merge it falls inside, its a:extLst removed, its text body reduced to the first paragraph's a:pPr and
// a:endParaRPr after a:bodyPr and a:lstStyle; a cell without a text body
// gets an empty one, first in the cell as CT_TableCell orders it.
func (w *Workspace) emptyCell(h *core.Handle, part string, tc *tree.Node, in covered) error {
	for _, a := range []string{"gridSpan", "rowSpan", "hMerge", "vMerge"} {
		if err := h.RemoveNodeAttr(tc, a); err != nil {
			return err
		}
	}
	if in.attr != "" {
		if err := h.SetNodeAttr(tc, in.attr, in.span); err != nil {
			return err
		}
	}
	if in.hMerge {
		if err := h.SetNodeAttr(tc, "hMerge", "1"); err != nil {
			return err
		}
	}
	if in.vMerge {
		if err := h.SetNodeAttr(tc, "vMerge", "1"); err != nil {
			return err
		}
	}
	if lst := derive.Child(tc, derive.DML, "extLst"); lst != nil {
		if err := h.RemoveNode(lst); err != nil {
			return err
		}
	}
	body := derive.Child(tc, derive.DML, "txBody")
	if body == nil {
		return w.newCellBody(part, tc)
	}
	first := true
	var drop []*tree.Node
	for c := range body.ElementsSeq() {
		if !derive.Is(c, derive.DML, "p") {
			continue
		}
		if !first {
			drop = append(drop, c)
			continue
		}
		first = false
		for pc := range c.ElementsSeq() {
			if !derive.Is(pc, derive.DML, "pPr") && !derive.Is(pc, derive.DML, "endParaRPr") {
				drop = append(drop, pc)
			}
		}
	}
	for _, n := range drop {
		if err := h.RemoveNode(n); err != nil {
			return err
		}
	}
	if first {
		// A body without a paragraph (not schema-valid) gets one.
		return w.insertFragment(part, body, nil, "<%[1]sp/>")
	}
	return nil
}

// newCellBody gives the new cell tc an empty text body, first in the
// cell.
func (w *Workspace) newCellBody(part string, tc *tree.Node) error {
	return w.insertFragment(part, tc, tc.FirstElement(), "<%[1]stxBody><%[1]sbodyPr/><%[1]slstStyle/><%[1]sp/></%[1]stxBody>")
}

// insertFragment parses layout (a format with %[1]s for the DrawingML
// prefix of in, "a:" or "" for a default namespace) in the scope of in
// and inserts it before before, or at the end of in when before is nil.
func (w *Workspace) insertFragment(part string, in, before *tree.Node, layout string) error {
	prefix := ""
	if i := strings.IndexByte(in.Name(), ':'); i >= 0 {
		prefix = in.Name()[:i+1]
	}
	nodes, err := w.core.Parse(in, fmt.Appendf(nil, layout, prefix), nil)
	if err != nil {
		return err
	}
	if len(nodes) != 1 {
		return errors.New("a new cell body did not parse as one element")
	}
	pos := core.Into(in)
	if before != nil {
		pos = core.Before(before)
	}
	return w.core.Insert(part, pos, nodes[0], nil)
}

// DeleteLines deletes count rows (or columns) of the table frame at ref
// from line at (1-based), in every branch, and declares the frame as the
// plan's target. A region merged across the deleted lines and others
// loses the deleted ones from its span, on every cell that states it; a region whose anchor cell is
// deleted while it reaches past the deleted lines is refused
// (ErrMergeCut), and so is deleting every row or column (ErrLastLine).
// The frame's a:ext shrinks by the deleted lines' size, or becomes the
// remaining lines' size when it is smaller than the deleted ones
// (shrunk).
func (w *Workspace) DeleteLines(ref Ref, l Line, at, count int) error {
	brs, frames, err := w.tableBranches(ref)
	if err != nil {
		return err
	}
	for _, b := range brs {
		n := b.count(l)
		switch {
		case at < 1 || at > n:
			return fmt.Errorf("%w: the table has %d %ss; there is no %s %d", ErrNoObject, n, l, l, at)
		case at-1+count > n:
			return fmt.Errorf("%w: the table has %d %ss; %d from %s %d reach past the last", ErrNoObject, n, l, count, l, at)
		case count >= n:
			return fmt.Errorf("%w: deleting %d of the %d %ss of the table would leave none; delete the table instead", ErrLastLine, count, n, l)
		}
	}
	// Check every branch before changing any.
	for bi := range brs {
		if err := checkSizes(&brs[bi], l); err != nil {
			return err
		}
		if err := checkCut(brs[bi].grid, l, at-1, count); err != nil {
			return err
		}
	}
	h := w.core.Target(ref.part, ref.String(), frames)
	for bi := range brs {
		if err := deleteBranch(h, &brs[bi], l, at-1, count); err != nil {
			return err
		}
	}
	return nil
}

// checkCut refuses deleting lines [lo, lo+count) along l when a merged
// region's anchor is among them while the region reaches past them.
func checkCut(g derive.Table, l Line, lo, count int) error {
	hi := lo + count
	for _, a := range anchors(g, l) {
		if a.along >= lo && a.along < hi && a.along+a.span > hi {
			r, c := a.along, a.over
			if l == Columns {
				r, c = a.over, a.along
			}
			return fmt.Errorf("%w: row %d cell %d spans %ss %d to %d, and deleting %ss %d to %d would delete the cell that holds the merge but not all the %ss it covers; delete them all, or delete the others first",
				ErrMergeCut, r+1, c+1, l, a.along+1, a.along+a.span, l, lo+1, hi, l)
		}
	}
	return nil
}

// deleteBranch is DeleteLines on one branch, checked by checkCut; lo is
// 0-based.
func deleteBranch(h *core.Handle, b *tableBranch, l Line, lo, count int) error {
	hi := lo + count
	for _, a := range spanning(b.grid, l) {
		if a.along >= lo {
			continue // after the deleted lines, or deleted with them
		}
		overlap := min(a.along+a.span, hi) - lo
		if overlap <= 0 {
			continue
		}
		var err error
		if s := a.span - overlap; s == 1 {
			err = h.RemoveNodeAttr(a.cell.Elem, spanAttr(l))
		} else {
			err = h.SetNodeAttr(a.cell.Elem, spanAttr(l), strconv.Itoa(s))
		}
		if err != nil {
			return err
		}
	}
	if l == Rows {
		for i := lo; i < hi; i++ {
			if err := h.RemoveNode(b.rows[i]); err != nil {
				return err
			}
		}
	} else {
		for i := lo; i < hi; i++ {
			if err := h.RemoveNode(b.cols[i]); err != nil {
				return err
			}
		}
		for _, row := range b.grid.Cells {
			for i := lo; i < hi; i++ {
				if err := h.RemoveNode(row[i].Elem); err != nil {
					return err
				}
			}
		}
	}
	return resize(h, b, l, shrunk(b, l, lo, hi))
}

// shrunk returns the frame's size along l once lines [lo, hi) are
// deleted: smaller by their size, or, when the frame is smaller than
// the deleted lines (a frame smaller than its grid, as Google Slides
// writes), the size of the lines that remain, since PowerPoint lays a
// table out at least as large as its grid.
//
// The sums are float64, as in grown, so that no number of lines
// overflows; they are exact up to 2^53 EMU, far past the frame's range.
func shrunk(b *tableBranch, l Line, lo, hi int) float64 {
	cur, sizes := b.cy, b.grid.Rows
	if l == Columns {
		cur, sizes = b.cx, b.grid.Cols
	}
	var del, rest float64
	for i, v := range sizes {
		if i >= lo && i < hi {
			del += float64(v)
		} else {
			rest += float64(v)
		}
	}
	if v := float64(cur) - del; v >= 0 {
		return v
	}
	return rest
}
