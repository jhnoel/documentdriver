package read

import (
	"errors"
	"slices"
	"sort"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// RangeRead is what Ranges reads of a range: the fields of CellsResult
// that apply compares or shows.
type RangeRead struct {
	Cells     *CellMap
	Truncated *Truncated
	// Hyperlinks is empty unless asked for.
	Hyperlinks []HyperlinkEntry
}

// RangesRequest is what a read of several ranges shows of each.
type RangesRequest struct {
	// Limit is CellsRequest.Limit, of each range on its own.
	Limit int
	// Hyperlinks asks for the ranges' hyperlinks. Without it the package
	// must be one scanned in full before (CellsRequest.CellsOnly).
	Hyperlinks bool
}

// Ranges calls each once for every address of ids, with its index and
// what Cells returns for it: the same cells, cut and error, each range
// counting its own limit and output budget. The ranges of one sheet are
// read in one scan of it, up to the last row of them all, so the cost is
// that of the sheet and of the cells returned, not of a scan a range;
// they are held together until the scan ends. The calls come sheet by
// sheet, not in the order of ids; an error each returns ends the read
// and is returned.
func Ranges(input []byte, ids []string, req RangesRequest, opt Options, each func(i int, r RangeRead, err error) error) error {
	alone := func(i int) error {
		c, err := Cells(input, CellsRequest{Range: ids[i], Limit: req.Limit, CellsOnly: !req.Hyperlinks}, opt)
		if err != nil {
			return each(i, RangeRead{}, err)
		}
		return each(i, RangeRead{Cells: c.Cells, Truncated: c.Truncated, Hyperlinks: c.Hyperlinks}, nil)
	}
	// A range alone, or in a package that does not open, needs no book.
	var b *Book
	if len(ids) > 1 {
		if opened, err := openBook(input, opt); err == nil {
			b = opened
			defer b.Close()
		}
	}
	if b == nil {
		for i := range ids {
			if err := alone(i); err != nil {
				return err
			}
		}
		return nil
	}
	sheets, single := b.bands(ids, req, opt)
	for _, bands := range sheets {
		u := b.readBands(bands, req)
		for i, bd := range bands {
			bands[i] = nil // each range's cells go once they are given
			if u == nil || bd.failed {
				// What the scan of them all cannot read is read range
				// by range.
				single = append(single, bd.at)
			} else if err := each(bd.at, u.finish(bd, req, opt), nil); err != nil {
				return err
			}
		}
	}
	for _, i := range single {
		if err := alone(i); err != nil {
			return err
		}
	}
	return nil
}

// band is one range of a sheet being read: its index in the request, its
// target and the state of its read. failed says the read has an error.
type band struct {
	at     int
	t      target
	rd     *reader
	failed bool
}

// bands returns the ranges of ids to read together, by sheet and each
// sheet's by first row, and the indexes of those to read alone: a whole
// sheet, one that is no worksheet and an address that does not resolve.
func (b *Book) bands(ids []string, req RangesRequest, opt Options) (sheets [][]*band, single []int) {
	places := map[*SheetInfo]int{}
	for i, id := range ids {
		t, err := b.resolve(id, "")
		if err != nil || t.whole || t.sheet.Kind != Worksheet {
			single = append(single, i)
			continue
		}
		k, ok := places[t.sheet]
		if !ok {
			k = len(sheets)
			places[t.sheet] = k
			sheets = append(sheets, nil)
		}
		sheets[k] = append(sheets[k], &band{at: i, t: t, rd: &reader{limit: req.Limit, out: &CellMap{}, maxBytes: opt.maxOutput()}})
	}
	for _, bands := range sheets {
		slices.SortStableFunc(bands, func(a, b *band) int { return a.t.r1 - b.t.r1 })
	}
	return sheets, single
}

// readBands scans the sheet of bands (at least one, all on it, by first
// row) once for the cells of each, and returns the sheet's units; nil
// when the scan fails or the package passes a limit.
func (b *Book) readBands(bands []*band, req RangesRequest) *sheetUnits {
	sh := bands[0].t.sheet
	defer b.Forget(sh)
	text, err := b.SheetText(sh)
	if err != nil || b.Err() != nil {
		return nil
	}
	conv := newConverter(b, sh.Name)
	hull := bands[0].t
	for _, bd := range bands {
		bd.rd.conv = conv
		hull.c1, hull.r2, hull.c2 = min(hull.c1, bd.t.c1), max(hull.r2, bd.t.r2), max(hull.c2, bd.t.c2)
	}
	// The ranges whose rows hold the current one, and those that start
	// below it.
	var active []*band
	below := bands
	row := func(sr *sheet.Row) error {
		for len(below) > 0 && below[0].t.r1 <= sr.Num {
			active, below = append(active, below[0]), below[1:]
		}
		conv.ix = sr.Index
		active = slices.DeleteFunc(active, func(bd *band) bool {
			if bd.t.r2 < sr.Num {
				return true
			}
			from := sort.Search(len(sr.Cells), func(i int) bool { return sr.Cells[i].Col >= bd.t.c1 })
			n := sort.Search(len(sr.Cells)-from, func(i int) bool { return sr.Cells[from+i].Col > bd.t.c2 })
			if n == 0 {
				return false
			}
			err := bd.rd.cells(sr.Num, sr.Cells[from:from+n])
			bd.failed = err != nil && !errors.Is(err, sheet.ErrStopRows)
			return err != nil
		})
		if len(active) == 0 && len(below) == 0 {
			return sheet.ErrStopRows
		}
		return nil
	}
	ix, err := sheet.Scan(text, sheet.ScanOptions{From: hull.r1, To: hull.r2, ColFrom: hull.c1, ColTo: hull.c2, Row: row, SkimAfterBand: !req.Hyperlinks})
	if err != nil || b.Err() != nil {
		return nil
	}
	u := newSheetUnits(b.units(sh, text, ix, sheet.Box{R1: 1, C1: 1, R2: formula.MaxRows, C2: formula.MaxCols}))
	if b.Err() != nil {
		return nil
	}
	if _, _, r2, _, ok := ix.UsedRange(); ok {
		u.used = r2
	}
	return u
}

// sheetUnits are the units of a whole sheet, indexed by the rows they
// span.
type sheetUnits struct {
	// used is the last row of the sheet's used range (0: none).
	used int
	// geo is each unit's geometry, by first row; those of hyperlinks
	// have their index in links, the others -1.
	geo []placedUnit
	// last[i] is the last row that geo[:i+1] reach.
	last  []int
	links []HyperlinkEntry
}

// placedUnit is a unit's geometry and its index in sheetUnits.links.
type placedUnit struct {
	unitGeo
	link int
}

// newSheetUnits indexes the units of u.
func newSheetUnits(u *pageUnits) *sheetUnits {
	s := &sheetUnits{links: u.hyperlinks}
	for k := range u.geo {
		for i, g := range u.geo[k] {
			if k != listHyperlinks {
				i = -1
			}
			s.geo = append(s.geo, placedUnit{g, i})
		}
	}
	slices.SortStableFunc(s.geo, func(a, b placedUnit) int { return a.first - b.first })
	s.last = make([]int, len(s.geo))
	last := 0
	for i, g := range s.geo {
		last = max(last, g.last)
		s.last[i] = last
	}
	return s
}

// startingBy returns how many units begin in row row or before.
func (s *sheetUnits) startingBy(row int) int {
	return sort.Search(len(s.geo), func(i int) bool { return s.geo[i].first > row })
}

// meeting returns the units with a cell in rect, by first row.
func (s *sheetUnits) meeting(rect sheet.Box) []placedUnit {
	from := sort.SearchInts(s.last, rect.R1)
	var out []placedUnit
	for i, to := from, s.startingBy(rect.R2); i < to; i++ {
		if s.geo[i].last >= rect.R1 && meets(s.geo[i].boxes, rect) {
			out = append(out, s.geo[i])
		}
	}
	return out
}

// finish is the read of bd once its sheet is scanned: what Cells does
// after its scan, for a range.
func (s *sheetUnits) finish(bd *band, req RangesRequest, opt Options) RangeRead {
	t, rd := bd.t, bd.rd
	rect := sheet.Box{R1: t.r1, C1: t.c1, R2: t.r2, C2: t.c2}
	units := s.meeting(rect)
	loads := make([]rowLoad, 0, len(units))
	for _, g := range units {
		if g.first >= rect.R1 && g.first <= rect.R2 {
			loads = append(loads, rowLoad{row: g.first, n: 1, bytes: g.size})
		}
	}
	out := RangeRead{Cells: rd.out, Hyperlinks: []HyperlinkEntry{}}
	if cut := cutRows(rd.marks, sumLoads(loads), req.Limit, opt.maxOutput(), rd.cutRow, rd.sizeCut); cut.row > 0 {
		reach := 0
		for _, g := range units {
			if g.last >= cut.row {
				reach = max(reach, g.last)
			}
		}
		rd.takeBack(cut.row)
		_, next := t.rest(cut.row, s.used, reach)
		out.Truncated = &Truncated{Next: next}
		rect.R2 = min(rect.R2, cut.row-1)
	}
	if !req.Hyperlinks {
		return out
	}
	var links []int
	for _, g := range units {
		if g.link >= 0 && meets(g.boxes, rect) {
			links = append(links, g.link)
		}
	}
	slices.Sort(links)
	for _, i := range links {
		out.Hyperlinks = append(out.Hyperlinks, s.links[i])
	}
	return out
}
