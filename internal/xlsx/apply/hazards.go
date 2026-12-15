package apply

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// A hazard's id is an address in the document the plan leaves (ruling
// C12): a ref-error an earlier op reported follows every later insert,
// delete and rename of the plan, as changed units do (rebase), and one
// whose cell, range or name a later op removed is dropped.

// followIDs returns the ref-error ids earlier ops reported, moved
// through what one op did (env): its structural edits, its sheet
// renames and the names it deleted. A cell or range on a sheet an edit
// shifts moves as a changed range does (shiftUnit: a range a delete
// cuts shrinks, one it removes whole goes); a renamed sheet's cells,
// ranges and scoped names take the new name; a name the op deleted
// goes. Ids on a sheet the op deleted are dropRemovedIDs'.
func followIDs(ids []string, env *ops.Env) []string {
	if len(env.Shifted) == 0 && len(env.Renamed) == 0 && len(env.Deleted) == 0 {
		return ids
	}
	gone := map[string]bool{}
	for _, d := range env.Deleted {
		if ref, err := model.ParseRef(d); err == nil && ref.Kind == model.RefName {
			gone[unitKey(model.RefName, ref.Sheet, ref.Name)] = true
		}
	}
	out := ids[:0]
	for _, id := range ids {
		if moved, ok := followID(id, env, gone); ok {
			out = append(out, moved)
		}
	}
	return out
}

// followID is followIDs for one id; false when the op removed what it
// names. An id that does not parse, or that nothing the op did reaches,
// is returned as it is.
func followID(id string, env *ops.Env, gone map[string]bool) (string, bool) {
	ref, err := model.ParseRef(id)
	if err != nil {
		return id, true
	}
	switch ref.Kind {
	case model.RefName:
		if gone[unitKey(model.RefName, ref.Sheet, ref.Name)] {
			return "", false
		}
		for _, rn := range env.Renamed {
			id = renameNameID(id, rn[0], rn[1])
		}
		return id, true
	case model.RefRange:
	default:
		return id, true
	}
	moved := false
	sheet, rng := ref.Sheet, ref.Range
	if rng.Kind == formula.Cells {
		r1, c1, r2, c2 := rng.Bounds()
		u := ops.Unit{Kind: ops.UnitRange, Sheet: sheet, R1: r1, C1: c1, R2: r2, C2: c2}
		for _, e := range env.Shifted {
			if !strings.EqualFold(u.Sheet, e.Sheet) {
				continue
			}
			var ok bool
			if u, ok = shiftUnit(u, e); !ok {
				return "", false
			}
			moved = true
		}
		if moved {
			rng = formula.Range{Kind: formula.Cells, From: formula.Cell{Row: u.R1, Col: u.C1}, To: formula.Cell{Row: u.R2, Col: u.C2}, Single: u.R1 == u.R2 && u.C1 == u.C2}
		}
	}
	for _, rn := range env.Renamed {
		if strings.EqualFold(sheet, rn[0]) {
			sheet, moved = rn[1], true
		}
	}
	if !moved {
		return id, true
	}
	return model.Qualified(sheet, rng), true
}

// goneSheets returns the names (as they were when deleted) of the
// sheets one op deleted that the input had: a reference to one of them
// that the plan leaves, while no sheet of the output takes its name, is
// a dangling-link (ruling C10). A sheet the plan made is left out (a
// location naming it named a sheet the input lacked).
func (o *origins) goneSheets(removed []string) []string {
	var out []string
	for _, name := range removed {
		if _, input := o.sheet(name); input {
			out = append(out, name)
		}
	}
	return out
}

// danglingHazards returns the dangling-link hazards of the plan's end
// state ws (ruling C10): the references ops.DanglingLinks finds to the
// sheets in gone that no sheet of ws is called, each once (by id and
// detail), new.
func danglingHazards(ws *edit.Workspace, gone []string) []plan.Hazard {
	var missing []string
	for _, name := range gone {
		if _, ok := ws.SheetRef(name); !ok {
			missing = append(missing, name)
		}
	}
	if len(missing) == 0 {
		return nil
	}
	var out []plan.Hazard
	seen := map[[2]string]bool{}
	for _, l := range ops.DanglingLinks(ws, missing) {
		if seen[[2]string{l.ID, l.Detail}] {
			continue
		}
		seen[[2]string{l.ID, l.Detail}] = true
		out = append(out, plan.Hazard{Kind: "dangling-link", ID: l.ID, Detail: l.Detail, New: true})
	}
	return out
}
