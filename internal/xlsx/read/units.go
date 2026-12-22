package read

import (
	"fmt"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// The unit lists of a cell read, which --limit counts with the cells
// (ruling B53): each entry is counted once, at the row of its first
// cell, and listed on every page whose rows it meets.
const (
	listMerges = iota
	listHyperlinks
	listValidations
	listCondFormats
	nLists
)

// listNames are the lists as the truncation note names them.
var listNames = [nLists]string{"merges", "hyperlinks", "validations", "conditional formats"}

// unitGeo is one list entry's areas, the first and last rows and the
// columns they span, and an upper estimate of its encoded size.
type unitGeo struct {
	boxes       []sheet.Box
	first, last int
	left, right int
	size        int
}

// newUnitGeo returns the geometry of an entry with areas boxes (at
// least one) and encoded size size.
func newUnitGeo(boxes []sheet.Box, size int) unitGeo {
	g := unitGeo{boxes: boxes, first: boxes[0].R1, last: boxes[0].R2, left: boxes[0].C1, right: boxes[0].C2, size: size}
	for _, b := range boxes[1:] {
		g.first, g.last = min(g.first, b.R1), max(g.last, b.R2)
		g.left, g.right = min(g.left, b.C1), max(g.right, b.C2)
	}
	return g
}

// jsonSize is the encoded size of v through cli.Marshal (cli.Size, which
// counts without building the output; an estimate of a list entry's
// share of the output), or a fixed 256 when it does not encode.
func jsonSize(v any) int {
	n, err := cli.Size(v)
	if err != nil {
		return 256
	}
	return n + 1
}

// pageUnits are a read's unit lists over its whole rectangle, before
// the cut: the entries and, per list, each entry's geometry.
type pageUnits struct {
	merges      []string
	hyperlinks  []HyperlinkEntry
	validations []ValidationEntry
	condFormats []CondFormatEntry
	geo         [nLists][]unitGeo
}

// rowLoad is what one row adds to a read: its entries (cells and the
// units that begin in it) and their estimated bytes.
type rowLoad struct {
	row, n, bytes int
}

// startLoads returns, in row order, the units that begin in rows from..to
// (first row of their areas), summed per row: one pass over the lists
// and one sort, never a search per row.
func (u *pageUnits) startLoads(from, to int) []rowLoad {
	n := 0
	for k := range u.geo {
		n += len(u.geo[k])
	}
	loads := make([]rowLoad, 0, n)
	for k := range u.geo {
		for _, g := range u.geo[k] {
			if g.first >= from && g.first <= to {
				loads = append(loads, rowLoad{row: g.first, n: 1, bytes: g.size})
			}
		}
	}
	return sumLoads(loads)
}

// sumLoads returns loads in row order, those of one row added up; it
// reuses their array.
func sumLoads(loads []rowLoad) []rowLoad {
	slices.SortFunc(loads, func(a, b rowLoad) int { return a.row - b.row })
	out := loads[:0]
	for _, l := range loads {
		if k := len(out); k > 0 && out[k-1].row == l.row {
			out[k-1].n++
			out[k-1].bytes += l.bytes
			continue
		}
		out = append(out, l)
	}
	return out
}

// reach returns the last row and the columns spanned by the units that
// reach row from or later; ok is false when none does.
func (u *pageUnits) reach(from int) (last, left, right int, ok bool) {
	for k := range u.geo {
		for _, g := range u.geo[k] {
			if g.last < from {
				continue
			}
			if !ok {
				last, left, right, ok = g.last, g.left, g.right, true
				continue
			}
			last, left, right = max(last, g.last), min(left, g.left), max(right, g.right)
		}
	}
	return last, left, right, ok
}

// keep narrows every list to the entries that meet rect and returns how
// many of how many each list kept.
func (u *pageUnits) keep(rect sheet.Box) (kept, total [nLists]int) {
	for k := range u.geo {
		total[k] = len(u.geo[k])
		var mask []bool
		for _, g := range u.geo[k] {
			mask = append(mask, meets(g.boxes, rect))
		}
		switch k {
		case listMerges:
			u.merges = filterBy(u.merges, mask)
		case listHyperlinks:
			u.hyperlinks = filterBy(u.hyperlinks, mask)
		case listValidations:
			u.validations = filterBy(u.validations, mask)
		case listCondFormats:
			u.condFormats = filterBy(u.condFormats, mask)
		}
		u.geo[k] = filterBy(u.geo[k], mask)
		kept[k] = len(u.geo[k])
	}
	return kept, total
}

// filterBy returns the elements of s whose mask entry is true, in order,
// reusing s's array.
func filterBy[T any](s []T, mask []bool) []T {
	out := s[:0]
	for i, v := range s {
		if mask[i] {
			out = append(out, v)
		}
	}
	return out
}

// pageCut is where a read stops when cells and unit list entries count
// together against the limit and the output budget.
type pageCut struct {
	// row is the first row not returned (0: not cut); sizeCut says the
	// output budget cut it, not --limit.
	row     int
	sizeCut bool
	// overRow is a first row whose entries alone pass --limit (it is
	// read whole), and overN its entries; 0 when there is none.
	overRow, overN int
}

// cutRows walks the rows the scan returned (marks, cumulative, in row
// order) together with the rows units begin in (starts) and returns the
// first row at which the entries would pass limit (when limit > 0) or
// the bytes maxBytes, once something was taken: a first row is always
// taken whole. scanCut is the row the scan itself stopped at (0: none);
// the cut is never after it.
func cutRows(marks []rowMark, starts []rowLoad, limit, maxBytes, scanCut int, scanSize bool) pageCut {
	var c pageCut
	count, bytes := 0, 0
	prevN, prevB := 0, 0
	i, j := 0, 0
	for i < len(marks) || j < len(starts) {
		row := 0
		switch {
		case j >= len(starts) || (i < len(marks) && int(marks[i].row) <= starts[j].row):
			row = int(marks[i].row)
		default:
			row = starts[j].row
		}
		if scanCut > 0 && row >= scanCut {
			break
		}
		n, b := 0, 0
		if i < len(marks) && int(marks[i].row) == row {
			n, b = int(marks[i].count)-prevN, int(marks[i].bytes)-prevB
			prevN, prevB = int(marks[i].count), int(marks[i].bytes)
			i++
		}
		if j < len(starts) && starts[j].row == row {
			n, b = n+starts[j].n, b+starts[j].bytes
			j++
		}
		if count > 0 && limit > 0 && count+n > limit {
			c.row = row
			return c
		}
		if count > 0 && bytes+b > maxBytes {
			c.row, c.sizeCut = row, true
			return c
		}
		if count == 0 && limit > 0 && n > limit {
			c.overRow, c.overN = row, n
		}
		count, bytes = count+n, bytes+b
	}
	c.row, c.sizeCut = scanCut, scanCut > 0 && scanSize
	return c
}

// listedNote is the part of the truncation note that says how many of
// each list that was cut a read gave: "9400 of 50000 merges listed", or
// "" when no list was cut.
func listedNote(kept, total [nLists]int) string {
	var parts []string
	for k := range kept {
		if kept[k] < total[k] {
			parts = append(parts, fmt.Sprintf("%d of %d %s", kept[k], total[k], listNames[k]))
		}
	}
	if len(parts) == 0 {
		return ""
	}
	return strings.Join(parts, ", ") + " listed"
}

// units builds the read's unit lists over page, a rectangle of sheet sh
// (text its part, ix its Index): the merges that meet it, and the
// hyperlinks, validations and conditional formats as their builders
// give them, each entry with its geometry.
func (b *Book) units(sh *SheetInfo, text string, ix *sheet.Index, page sheet.Box) *pageUnits {
	// Each list and its geometry is sized once, to the entries that meet
	// the page, and one backing array holds every merge's one area: no
	// regrowth and no slice per merge.
	n := 0
	for _, m := range ix.Merges() {
		if mergeBox(m).Meets(page) {
			n++
		}
	}
	u := &pageUnits{merges: make([]string, 0, n)}
	mergeBoxes := make([]sheet.Box, 0, n)
	u.geo[listMerges] = make([]unitGeo, 0, n)
	for _, m := range ix.Merges() {
		box := mergeBox(m)
		if !box.Meets(page) {
			continue
		}
		at := model.Qualified(sh.Name, m)
		u.merges = append(u.merges, at)
		mergeBoxes = append(mergeBoxes, box)
		k := len(mergeBoxes)
		u.geo[listMerges] = append(u.geo[listMerges], newUnitGeo(mergeBoxes[k-1:k:k], len(at)+3))
	}
	var boxes [][]sheet.Box
	u.hyperlinks, boxes = b.hyperlinks(sh, ix.Hyperlinks(), page.R1, page.C1, page.R2, page.C2)
	u.geo[listHyperlinks] = make([]unitGeo, 0, len(u.hyperlinks))
	for i := range u.hyperlinks {
		u.geo[listHyperlinks] = append(u.geo[listHyperlinks], newUnitGeo(boxes[i], jsonSize(&u.hyperlinks[i])))
	}
	u.validations, boxes = b.validations(sh, text, ix, page.R1, page.C1, page.R2, page.C2)
	u.geo[listValidations] = make([]unitGeo, 0, len(u.validations))
	for i := range u.validations {
		u.geo[listValidations] = append(u.geo[listValidations], newUnitGeo(boxes[i], jsonSize(&u.validations[i])))
	}
	u.condFormats, boxes = b.condFormats(sh, text, ix, page.R1, page.C1, page.R2, page.C2)
	u.geo[listCondFormats] = make([]unitGeo, 0, len(u.condFormats))
	for i := range u.condFormats {
		u.geo[listCondFormats] = append(u.geo[listCondFormats], newUnitGeo(boxes[i], jsonSize(&u.condFormats[i])))
	}
	return u
}

// mergeBox returns the cells merge m covers as a box.
func mergeBox(m formula.Range) sheet.Box {
	r1, c1, r2, c2 := m.Bounds()
	return sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}
}
