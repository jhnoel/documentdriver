package shift

import (
	"cmp"
	"slices"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// otherShared collects the shared-formula groups of another worksheet
// whose master reads the edited sheet (OtherSheet). No cell of that
// sheet moves, but each member reads the master's text from its own
// cell, so an edit may move the references of some members and not of
// others.
type otherShared struct {
	groups []SharedGroup
	// index is the place in groups of each collected master, by
	// RawCell.Master.
	index map[int]int
	// nextSI is above every si of the sheet's shared formulas.
	nextSI int
}

// noteSI keeps nextSI above cell's si.
func (o *otherShared) noteSI(cell *sheet.RawCell) {
	if cell.F.Type == sheet.Shared {
		o.nextSI = max(o.nextSI, cell.F.SI+1)
	}
}

// addMaster starts a group at cell when cell is a shared formula's
// master that reads name, and reports whether it did.
func (o *otherShared) addMaster(cell *sheet.RawCell, name string) bool {
	if cell.Master == 0 || !formula.ReadsSheet(cell.F.Text, name) {
		return false
	}
	if o.index == nil {
		o.index = map[int]int{}
	}
	at := formula.Cell{Row: cell.Row, Col: cell.Col}
	o.index[cell.Master] = len(o.groups)
	o.groups = append(o.groups, SharedGroup{SI: cell.F.SI, Master: at, Text: cell.F.Text, Members: []formula.Cell{at}})
	return true
}

// addChild adds cell, a formula cell without text, to the collected
// group it belongs to, if any.
func (o *otherShared) addChild(cell *sheet.RawCell) {
	if i, ok := o.index[cell.Master]; ok {
		o.groups[i].Members = append(o.groups[i].Members, formula.Cell{Row: cell.Row, Col: cell.Col})
	}
}

// rewrites returns edits and stats with those of the collected groups
// for e added, in cell order: a group whose members all read true from
// the shifted master keeps its type, ref and si, with the master's text
// rewritten when it changes; any other is split into the groups and the
// plain formulas that read true (PlanShared). room is checkRoom's.
func (o *otherShared) rewrites(edits []FormulaEdit, stats Stats, sh formula.Sheets, e formula.Edit, room int64) ([]FormulaEdit, Stats, error) {
	if len(o.groups) == 0 {
		return edits, stats, nil
	}
	if err := checkRoom(o.groups, sh, e, room); err != nil {
		return nil, Stats{}, err
	}
	cells, st, err := PlanShared(o.groups, o.nextSI, sh, e)
	if err != nil {
		return nil, Stats{}, err
	}
	for _, g := range o.groups {
		for _, c := range g.Members {
			cell, ok := cells[c]
			switch {
			case !ok || cell.Kept && (!cell.Master || cell.Text == g.Text):
			case cell.Shared && !cell.Kept && !cell.Master && cell.SI == g.SI && c != g.Master:
				// It stays a child of the si it has.
			case cell.Shared && !cell.Kept:
				edits = append(edits, FormulaEdit{Row: c.Row, Col: c.Col, Text: cell.Text, Shared: true, SI: cell.SI, Ref: cell.Ref})
			default:
				edits = append(edits, FormulaEdit{Row: c.Row, Col: c.Col, Text: cell.Text, Plain: !cell.Shared})
			}
		}
	}
	slices.SortStableFunc(edits, func(a, b FormulaEdit) int {
		return cmp.Or(cmp.Compare(a.Row, b.Row), cmp.Compare(a.Col, b.Col))
	})
	stats.Adjusted += st.Adjusted
	stats.RefErrors = append(stats.RefErrors, st.RefErrors...)
	slices.SortStableFunc(stats.RefErrors, func(a, b string) int {
		ca, _ := formula.ParseCell(a)
		cb, _ := formula.ParseCell(b)
		return cmp.Or(cmp.Compare(ca.Row, cb.Row), cmp.Compare(ca.Col, cb.Col))
	})
	return edits, stats, nil
}
