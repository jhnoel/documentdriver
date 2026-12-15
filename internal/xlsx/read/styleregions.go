package read

import (
	"slices"
	"sort"

	"github.com/jhnoel/documentdriver/internal/xlsx/cellfmt"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// StyleRegion is one entry of read --detail styles: a rectangle of
// stored cells that share one format, and that format in range.format's
// fields (a plan that sends it back as range.format changes nothing).
type StyleRegion struct {
	At string `json:"at"`
	cellfmt.Format
}

// styler builds the style regions of a read, one row at a time: each
// row's stored cells with a format other than the default become runs
// of adjacent cells with the same format, and a run extends the
// rectangle above it when that rectangle spans the same columns with
// the same format and ended on the row before. Memory is the open
// rectangles of one row plus the regions found.
type styler struct {
	b      *Book
	styles *Styles
	sheet  string
	open   []rect
	done   []rect
	runs   []rect
	// rowStyled says a read row has a format of its own.
	rowStyled bool
}

// rect is a rectangle of cells r1..r2 by c1..c2 with one format.
type rect struct {
	r1, c1, r2, c2 int
	key            string
	format         cellfmt.Format
}

// newStyler returns the styler of a read of sheet name.
func newStyler(b *Book, name string) *styler {
	return &styler{b: b, styles: b.Styles(), sheet: name}
}

// row adds a scanned row's stored cells.
func (s *styler) row(sr *sheet.Row) {
	if sr.Styled {
		s.rowStyled = true
	}
	s.runs = s.runs[:0]
	for i := range sr.Cells {
		rc := &sr.Cells[i]
		if !rc.SOK {
			s.b.Notes.AddCell(model.NoteStyle, s.sheet, rc.Row, rc.Col, "a style index that does not parse is not shown")
			continue
		}
		f := s.styles.format(rc.S)
		for _, why := range f.reasons {
			s.b.Notes.AddCell(model.NoteStyle, s.sheet, rc.Row, rc.Col, why)
		}
		if f.key == "" {
			continue
		}
		if k := len(s.runs); k > 0 && s.runs[k-1].c2 == rc.Col-1 && s.runs[k-1].key == f.key {
			s.runs[k-1].c2 = rc.Col
			continue
		}
		s.runs = append(s.runs, rect{r1: rc.Row, c1: rc.Col, r2: rc.Row, c2: rc.Col, key: f.key, format: f.format})
	}
	// Merge the runs (ascending c1) with the open rectangles (ascending
	// c1): a match extends, an unmatched rectangle closes.
	next := make([]rect, 0, len(s.runs))
	i := 0
	for _, run := range s.runs {
		for i < len(s.open) && s.open[i].c1 < run.c1 {
			s.done = append(s.done, s.open[i])
			i++
		}
		if i < len(s.open) {
			o := s.open[i]
			if o.c1 == run.c1 && o.c2 == run.c2 && o.key == run.key && o.r2 == sr.Num-1 {
				o.r2 = sr.Num
				next = append(next, o)
				i++
				continue
			}
		}
		next = append(next, run)
	}
	s.done = append(s.done, s.open[i:]...)
	s.open = next
}

// finish returns the regions in the order of their top-left cells,
// clipped to the rows before cut (cut 0: none; a read the unit lists cut
// earlier than the scan), and notes row and column formats the regions
// cannot show: Excel gives them to the cells the file does not store.
func (s *styler) finish(ix *sheet.Index, c1, c2, cut int) []StyleRegion {
	s.done = append(s.done, s.open...)
	s.open = nil
	if cut > 0 {
		s.done = slices.DeleteFunc(s.done, func(r rect) bool { return r.r1 >= cut })
		for i := range s.done {
			s.done[i].r2 = min(s.done[i].r2, cut-1)
		}
	}
	sort.Slice(s.done, func(i, j int) bool {
		a, b := s.done[i], s.done[j]
		return a.r1 < b.r1 || (a.r1 == b.r1 && a.c1 < b.c1)
	})
	out := make([]StyleRegion, 0, len(s.done))
	for _, r := range s.done {
		out = append(out, StyleRegion{At: model.Area(s.sheet, r.r1, r.c1, r.r2, r.c2), Format: r.format})
	}
	if s.rowStyled || (ix != nil && len(ix.StyledCols(c1, c2)) > 0) {
		s.b.Notes.Add(model.NoteStyle, model.SheetID(s.sheet), "a row's or column's own format, which Excel gives the cells the file does not store, is not shown; only stored cells are listed")
	}
	return out
}
