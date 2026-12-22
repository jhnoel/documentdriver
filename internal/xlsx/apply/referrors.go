package apply

import (
	"cmp"
	"slices"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// refErrors are the ref-error ids the ops of a plan reported so far, in
// order, each an address after the latest op, with what dropOverwritten
// asks of them. A plan may write thousands of cells after a delete that
// left thousands of ids, so an op that only writes neither walks nor
// parses them.
type refErrors struct {
	ids []string
	// gone marks the ids an op wrote over.
	gone []bool
	// index finds the ids by what they name; nil until asked for, and
	// after ids moved or came.
	index *refIndex
	// othersHold is otherFormulasHold of a sheet, by its folded name, for
	// as long as every op only writes cells or names.
	othersHold map[string]bool
}

// refIndex is where refErrors holds the ids of cells and ranges, by
// folded sheet and in the order of their first cells, and those of
// names, by unitKey.
type refIndex struct {
	cells map[string][]refArea
	names map[string][]int
}

// refArea is the area of the id at index at.
type refArea struct {
	at int
	sheet.Box
}

// newRefIndex indexes ids by their places.
func newRefIndex(ids []string) *refIndex {
	ix := &refIndex{cells: map[string][]refArea{}, names: map[string][]int{}}
	for i, id := range ids {
		ref, err := model.ParseRef(id)
		switch {
		case err != nil:
		case ref.Kind == model.RefName:
			k := unitKey(model.RefName, ref.Sheet, ref.Name)
			ix.names[k] = append(ix.names[k], i)
		case ref.Kind == model.RefRange && ref.Range.Kind == formula.Cells:
			r1, c1, r2, c2 := ref.Range.Bounds()
			k := casefold.Simple(ref.Sheet)
			ix.cells[k] = append(ix.cells[k], refArea{i, sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}})
		}
	}
	for _, areas := range ix.cells {
		slices.SortFunc(areas, func(a, b refArea) int { return cmp.Or(a.R1-b.R1, a.C1-b.C1) })
	}
	return ix
}

// inside returns the indexes of the ids that name what unit u is or
// lies in: its name, or a cell or range inside its range.
func (ix *refIndex) inside(u ops.Unit) []int {
	switch u.Kind {
	case ops.UnitName:
		if ref, err := model.ParseRef(u.ID); err == nil {
			return ix.names[unitKey(model.RefName, ref.Sheet, ref.Name)]
		}
	case ops.UnitRange:
		areas := ix.cells[casefold.Simple(u.Sheet)]
		from, _ := slices.BinarySearchFunc(areas, u, func(a refArea, u ops.Unit) int { return cmp.Or(a.R1-u.R1, a.C1-u.C1) })
		var out []int
		for _, a := range areas[from:] {
			if a.R1 > u.R2 {
				break
			}
			if u.C1 <= a.C1 && a.R2 <= u.R2 && a.C2 <= u.C2 {
				out = append(out, a.at)
			}
		}
		return out
	}
	return nil
}

// extend adds the ids an op reported.
func (r *refErrors) extend(ids []string) {
	if len(ids) > 0 {
		r.ids, r.gone, r.index = append(r.ids, ids...), append(r.gone, make([]bool, len(ids))...), nil
	}
}

// left returns the ids no op wrote over, in the order reported.
func (r *refErrors) left() []string {
	var out []string
	for i, id := range r.ids {
		if !r.gone[i] {
			out = append(out, id)
		}
	}
	return out
}

// follow moves the ids through what one op did (env): dropRemovedIDs and
// followIDs.
func (r *refErrors) follow(env *ops.Env) {
	if len(env.Removed) == 0 && len(env.Shifted) == 0 && len(env.Renamed) == 0 && len(env.Deleted) == 0 {
		return
	}
	ids := followIDs(dropRemovedIDs(r.left(), env.Removed), env)
	*r = refErrors{}
	r.extend(ids)
}

// dropOverwritten drops the ids the op spec just wrote over (ruling
// C15): a cell or range that cell.set or range.set wrote whole (a unit
// it reported holds it), and a name name.set set. What the op wrote is
// the agent's, a #REF! typed into it included, so the shift's hazard
// goes; it stays when the sheet's conditional formats, validations or
// extension list hold a #REF! (a hazard there has the same id as its
// cells and cannot be told apart). Formatting ops and every other op
// leave the ids alone; what they emptied is found at the end (keepHeld).
func (r *refErrors) dropOverwritten(spec ops.Spec, env *ops.Env) {
	switch spec.(type) {
	case *ops.CellSet, *ops.RangeSet, *ops.NameSet:
	default:
		r.othersHold = nil
		return
	}
	if len(r.ids) == 0 {
		return
	}
	if r.index == nil {
		r.index = newRefIndex(r.ids)
	}
	for _, u := range env.Changed {
		inside := r.index.inside(u)
		if len(inside) == 0 || u.Kind == ops.UnitRange && r.othersHoldOn(u.Sheet, env) {
			continue
		}
		for _, i := range inside {
			r.gone[i] = true
		}
	}
}

// othersHoldOn is otherFormulasHold of sheet name, asked once.
func (r *refErrors) othersHoldOn(name string, env *ops.Env) bool {
	k := casefold.Simple(name)
	holds, ok := r.othersHold[k]
	if !ok {
		if r.othersHold == nil {
			r.othersHold = map[string]bool{}
		}
		holds = otherFormulasHold(env.WS, name)
		r.othersHold[k] = holds
	}
	return holds
}
