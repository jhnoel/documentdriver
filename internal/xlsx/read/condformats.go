package read

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/xlsx/cellfmt"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// condFormats returns the entries of the sheet's conditional formats
// (the conditionalFormatting elements at the Index's spans of text)
// that have a cell in rows r1..r2, columns c1..c2, each at its whole
// sqref, in document order, its rules as sheet.ShowRule shows them and
// each dxf as cellfmt.OfDxf does. Left out, each with a
// NoteConditionalFormat note: a block whose sqref does not parse, that
// belongs to a pivot table, that holds markup the tool does not model,
// or one of whose rules cannot be shown (a type that is not a schema
// value); every block the element cannot be read for; and every
// extension-list (x14) conditional format that meets the rectangle,
// which is read-only. Noted but shown: a read-only rule, and a dxf that
// shows in part or names no dxfs entry. The second result holds each
// entry's areas, for the read's cut.
func (b *Book) condFormats(sh *SheetInfo, text string, ix *sheet.Index, r1, c1, r2, c2 int) ([]CondFormatEntry, [][]sheet.Box) {
	out := []CondFormatEntry{}
	var areas [][]sheet.Box
	rect := sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}
	id := model.SheetID(sh.Name)
	for _, span := range ix.ConditionalFormatSpans() {
		blocks, err := sheet.ReadConditionalFormats(text[span[0]:span[1]])
		if err != nil {
			b.Notes.Add(model.NoteConditionalFormat, id, "a conditional format cannot be read; it is left out")
			continue
		}
		for _, blk := range blocks {
			if !blk.AreasOK {
				b.Notes.Add(model.NoteConditionalFormat, id, "a conditional format whose range does not parse is left out")
				continue
			}
			if !meets(blk.Areas, rect) {
				continue
			}
			at := SqrefAt(sh.Name, blk.Areas)
			switch {
			case blk.Pivot:
				b.Notes.Add(model.NoteConditionalFormat, at, "a pivot table's conditional format is read-only and left out")
				continue
			case blk.Opaque:
				b.Notes.Add(model.NoteConditionalFormat, at, "the conditional format holds markup the tool does not model; it is left out")
				continue
			}
			if e, ok := b.condFormatEntry(at, blk); ok {
				out = append(out, e)
				areas = append(areas, blk.Areas)
			}
		}
	}
	_, exts := ix.ValidationSpans()
	for _, x := range exts {
		sqrefs, err := sheet.X14ConditionalFormatSqrefs(text[x[0]:x[1]])
		if err != nil {
			continue // the sheet scanned, so this does not happen
		}
		for _, sq := range sqrefs {
			boxes, ok := sheet.SqrefBoxes(sq)
			if !ok {
				b.Notes.Add(model.NoteConditionalFormat, id, "an extension-list (x14) conditional format is read-only and left out")
				continue
			}
			if meets(boxes, rect) {
				b.Notes.Add(model.NoteConditionalFormat, SqrefAt(sh.Name, boxes), "an extension-list (x14) conditional format, such as an Excel 2010 data bar, is read-only and left out")
			}
		}
	}
	return out, areas
}

// condFormatEntry converts blk, at at, to its entry: false (with a
// note) when a rule cannot be shown. A read-only rule and a dxf that
// shows in part are noted at at.
func (b *Book) condFormatEntry(at string, blk sheet.CFBlock) (CondFormatEntry, bool) {
	e := CondFormatEntry{At: at, Rules: make([]CondRuleEntry, 0, len(blk.Rules))}
	row, col := sheet.TopLeft(blk.Areas)
	var notes []string
	add := func(reason string) {
		if !slices.Contains(notes, reason) {
			notes = append(notes, reason)
		}
	}
	for _, r := range blk.Rules {
		v, readOnly, ok := sheet.ShowRule(r, row, col)
		if !ok {
			b.Notes.Add(model.NoteConditionalFormat, at, "a rule's type, operator or priority is not a schema value; the conditional format is left out")
			return CondFormatEntry{}, false
		}
		if readOnly != "" {
			add(readOnly)
		}
		re := CondRuleEntry{Type: v.Type, Priority: v.Priority, Operator: v.Operator, Formulas: v.Formulas, Text: v.Text,
			Rank: v.Rank, Percent: v.Percent, Bottom: v.Bottom, AboveAverage: v.AboveAverage, EqualAverage: v.EqualAverage,
			StdDev: v.StdDev, StopIfTrue: v.StopIfTrue}
		if v.HasDxf {
			f, why, found := b.dxf(v.DxfID)
			switch {
			case !found && b.Styles() != nil && b.Styles().lists.DxfsAmbiguous:
				add("the styles part's dxfs list holds an mc:AlternateContent whose branches differ in entries; the format of a rule naming an entry after it is not shown")
			case !found:
				add("a rule's dxfId names no dxfs entry; its format is not shown")
			}
			for _, w := range why {
				add(w)
			}
			if !f.Empty() {
				re.Dxf = &f
			}
		}
		e.Rules = append(e.Rules, re)
	}
	for _, n := range notes {
		b.Notes.Add(model.NoteConditionalFormat, at, n)
	}
	return e, true
}

// dxf returns dxfs entry id of the workbook's styles as range.format's
// fields show it, the reasons for what they leave out, and false when
// there is no such entry (or no readable styles part).
func (b *Book) dxf(id int) (cellfmt.Format, []string, bool) {
	st := b.Styles()
	if st == nil || id < 0 || id >= len(st.lists.Dxfs) {
		return cellfmt.Format{}, nil, false
	}
	f, why := cellfmt.OfDxf(st.lists.Dxfs[id])
	return f, why, true
}
