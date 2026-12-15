package ops

import (
	"sort"

	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/numfmt"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// unchanged reports whether writing v into cell c of s leaves what read
// shows for the cell as it is, so that the write is a no-op that touches
// no bytes (contract §3, §7a: a value read shows writes back as itself).
// Equality is decided in read's decoded domain, never by re-serialising:
//
//   - A cell with a formula: v is a formula whose text is the formula read
//     shows (formula.Display of the stored text; a shared child's text is
//     its master's, translated). An <f> with no text (not a shared
//     child) shows no formula, and the cell is compared by its value.
//   - Any other cell: v is the value read.Value decodes from it (the
//     shared string, the number as a double, a date or time through the
//     cell's number format, the error literal, the boolean), of the same
//     kind: Date for a date without a time, DateTime with one, Time.
//   - Empty (range.set's null): the cell stores no value and no formula.
//
// It never refuses: a cell that cannot be decoded is not unchanged, and
// the write goes the usual way.
func (e *Env) unchanged(s *edit.Sheet, c edit.Cell, v CellValue) bool {
	rc := &c.Raw
	if !c.Exists {
		return v.Kind == Empty
	}
	// An <f> without text that is not a shared child shows no formula in
	// read (a note says why), only its value: that value is what writes
	// back as itself.
	if rc.F.Present && (rc.F.Text != "" || rc.F.Type == sheet.Shared) {
		if v.Kind != Formula {
			return false
		}
		text, ok := currentFormula(s, c)
		return ok && text != "" && formula.Display(text) == v.Text
	}
	if v.Kind == Empty {
		return !rc.HasV && !rc.HasIS
	}
	got, ok := read.Value(rc, e.valueSource())
	if !ok {
		return false
	}
	switch v.Kind {
	case Number:
		return got.Kind == model.Number && got.Num == v.Num
	case String:
		return got.Kind == model.String && got.Text == v.Text
	case Bool:
		return got.Kind == model.Bool && got.Bool == v.Bool
	case Error:
		return got.Kind == model.Error && got.Text == v.Text
	case Date, DateTime:
		return got.Kind == model.Date && got.Text == v.Text
	case Time:
		return got.Kind == model.Time && got.Text == v.Text
	}
	return false
}

// valueSource is what read.Value needs of the working copy: its shared
// strings (none when they cannot be opened, as read shows them), its
// date system, and the number format of a cellXfs entry from the styles
// as the plan has left them (none when the part cannot be read).
func (e *Env) valueSource() read.ValueSource {
	src := read.ValueSource{Date1904: e.WS.Date1904(), SST: func() *sheet.SST {
		t, err := e.WS.SST()
		if err != nil {
			return nil
		}
		return t
	}}
	if st, err := e.WS.Styles(); err == nil {
		src.Kind = func(xf int) (numfmt.Kind, string, bool) {
			_, code, ok := st.NumFmt(xf)
			if !ok {
				return numfmt.General, "", false
			}
			return numfmt.Classify(code), code, true
		}
	}
	return src
}

// currentFormula returns the stored formula text of cell c of s: its own
// <f> text, or for a shared child the text of the master in effect at it
// (the latest master of its si before it in document order, as the
// sheet's index lists them and as the overlay still has it) translated to
// the child. ok is false when the master cannot be found.
func currentFormula(s *edit.Sheet, c edit.Cell) (string, bool) {
	f := c.Raw.F
	if f.Text != "" || f.Type != sheet.Shared {
		return f.Text, true
	}
	if !f.SIOK {
		return "", false
	}
	masters := s.Index().Masters()
	// Masters are in document order (an edit sheet's rows and cells are
	// ordered): the candidates precede the child.
	i := sort.Search(len(masters), func(i int) bool {
		m := masters[i]
		return m.Row > c.Row || (m.Row == c.Row && m.Col >= c.Col)
	})
	for i--; i >= 0; i-- {
		m := masters[i]
		if m.SI != f.SI {
			continue
		}
		cur, err := s.Cell(m.Row, m.Col)
		mf := cur.Raw.F
		if err != nil || !cur.Exists || !mf.Present || mf.Type != sheet.Shared || !mf.SIOK || mf.SI != f.SI || mf.Text == "" {
			return "", false
		}
		text, err := formula.Translate(mf.Text, formula.Cell{Row: m.Row, Col: m.Col}, formula.Cell{Row: c.Row, Col: c.Col})
		return text, err == nil
	}
	return "", false
}
