package read

import (
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// autoFilter returns the sheet's filter (the autoFilter element at the
// Index's span of text) when its range meets rows r1..r2, columns
// c1..c2, or nil. What the entry cannot show (sheet.ShowAutoFilter's
// reasons) is a NoteAutoFilter note each; a sheet with more than one
// autoFilter element, one that cannot be read, or one whose range does
// not parse is left out with a note.
func (b *Book) autoFilter(sh *SheetInfo, text string, ix *sheet.Index, r1, c1, r2, c2 int) *AutoFilterEntry {
	spans := ix.AutoFilterSpans()
	id := model.SheetID(sh.Name)
	switch {
	case len(spans) == 0:
		return nil
	case len(spans) > 1:
		b.Notes.Add(model.NoteAutoFilter, id, "the sheet has more than one autoFilter element; its filter is left out")
		return nil
	}
	f, err := sheet.ReadAutoFilter(text[spans[0][0]:spans[0][1]])
	if err != nil {
		b.Notes.Add(model.NoteAutoFilter, id, "the sheet's filter cannot be read; it is left out")
		return nil
	}
	if !f.RefOK {
		b.Notes.Add(model.NoteAutoFilter, id, "the sheet's filter has a range that does not parse; it is left out")
		return nil
	}
	if !f.Box.Meets(sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}) {
		return nil
	}
	e := &AutoFilterEntry{At: model.Area(sh.Name, f.Box.R1, f.Box.C1, f.Box.R2, f.Box.C2)}
	cols, left := sheet.ShowAutoFilter(f)
	for _, c := range cols {
		fc := FilterColumnEntry{Column: formula.ColumnName(c.Col), Values: c.Values, Blank: c.Blank, And: c.And}
		for _, cf := range c.Custom {
			fc.Custom = append(fc.Custom, CustomFilterEntry{Operator: cf.Operator, Value: cf.Value})
		}
		e.Columns = append(e.Columns, fc)
	}
	for _, why := range left {
		b.Notes.Add(model.NoteAutoFilter, e.At, why)
	}
	return e
}
