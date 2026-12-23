package apply

import (
	"cmp"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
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
	sh, rng := ref.Sheet, ref.Range
	if rng.Kind == formula.Cells {
		r1, c1, r2, c2 := rng.Bounds()
		u := ops.Unit{Kind: ops.UnitRange, Sheet: sh, R1: r1, C1: c1, R2: r2, C2: c2}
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
		if strings.EqualFold(sh, rn[0]) {
			sh, moved = rn[1], true
		}
	}
	if !moved {
		return id, true
	}
	return model.Qualified(sh, rng), true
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

// refErrorText is what a delete writes where a reference was: a
// ref-error hazard holds only while its subject still holds it.
const refErrorText = "#REF!"

// otherFormulasHold reports whether a formula of sheet name outside its
// cells (conditional formats, data validations, the extension list's
// x14 formats and validations) holds a #REF!, or cannot be read: true
// keeps a hazard on the sheet, which may be one of theirs.
func otherFormulasHold(ws *edit.Workspace, name string) bool {
	s, err := ws.Sheet(name)
	if err != nil {
		return true
	}
	for _, local := range []string{"conditionalFormatting", "dataValidations", "extLst"} {
		xml, present, err := s.Element(local)
		if err != nil {
			return true
		}
		if present && strings.Contains(xml, refErrorText) {
			return true
		}
	}
	return false
}

// keepHeld returns the ref-error ids of the plan's end state ws whose
// subject still holds a #REF! (ruling C15: hazards are computed against
// the output). A name is kept when its formula holds one; a cell or
// range when one of its cells has a formula that holds one or a shared
// formula's child (whose text is its master's), or when the sheet's
// other formulas hold one (otherFormulasHold). Ids of another form, and
// those on a sheet that cannot be read, are kept: no fact says they
// went; so are name ids when the names cannot be listed. Each sheet with ids is read once, over the box that holds them.
func keepHeld(ws *edit.Workspace, ids []string) []string {
	if len(ids) == 0 {
		return ids
	}
	type area struct{ r1, c1, r2, c2 int }
	keep := make([]bool, len(ids))
	areas := make([]area, len(ids))
	bySheet := map[string][]int{}
	var names map[string]bool
	var namesErr error // names cannot be listed: name ids are kept
	for i, id := range ids {
		ref, err := model.ParseRef(id)
		switch {
		case err != nil:
			keep[i] = true
		case ref.Kind == model.RefName:
			if names == nil {
				var ns []edit.DefinedName
				ns, namesErr = ws.DefinedNames()
				names = map[string]bool{}
				for _, n := range ns {
					if strings.Contains(n.Text, refErrorText) {
						names[unitKey(model.RefName, n.Sheet, n.Name)] = true
					}
				}
			}
			keep[i] = namesErr != nil || names[unitKey(model.RefName, ref.Sheet, ref.Name)]
		case ref.Kind == model.RefRange && ref.Range.Kind == formula.Cells:
			r1, c1, r2, c2 := ref.Range.Bounds()
			areas[i] = area{r1, c1, r2, c2}
			k := casefold.Simple(ref.Sheet)
			bySheet[k] = append(bySheet[k], i)
		default:
			keep[i] = true
		}
	}
	for _, k := range slices.Sorted(maps.Keys(bySheet)) {
		idx := bySheet[k]
		name := ids[idx[0]]
		ref, _ := model.ParseRef(name) //nolint:errcheck // parsed above
		s, err := ws.Sheet(ref.Sheet)
		if err != nil || otherFormulasHold(ws, ref.Sheet) {
			for _, i := range idx {
				keep[i] = true
			}
			continue
		}
		box := areas[idx[0]]
		for _, i := range idx[1:] {
			a := areas[i]
			box = area{min(box.r1, a.r1), min(box.c1, a.c1), max(box.r2, a.r2), max(box.c2, a.c2)}
		}
		var held [][2]int
		err = s.Each(box.r1, box.c1, box.r2, box.c2, func(c edit.Cell) error {
			f := c.Raw.F
			if f.Present && (strings.Contains(f.Text, refErrorText) || f.Text == "" && f.Type == sheet.Shared) {
				held = append(held, [2]int{c.Row, c.Col})
			}
			return nil
		})
		ws.Release(ref.Sheet)
		slices.SortFunc(held, compareCells) // a sheet may store its rows out of order
		if err != nil {
			for _, i := range idx {
				keep[i] = true
			}
			continue
		}
		for _, i := range idx {
			a := areas[i]
			keep[i] = holdsCell(held, sheet.Box{R1: a.r1, C1: a.c1, R2: a.r2, C2: a.c2})
		}
	}
	out := ids[:0]
	for i, id := range ids {
		if keep[i] {
			out = append(out, id)
		}
	}
	return out
}

// holdsCell reports whether one of cells (row, column), sorted, lies in
// box.
func holdsCell(cells [][2]int, box sheet.Box) bool {
	from, _ := slices.BinarySearchFunc(cells, [2]int{box.R1, box.C1}, compareCells)
	for _, p := range cells[from:] {
		if p[0] > box.R2 {
			break
		}
		if p[1] >= box.C1 && p[1] <= box.C2 {
			return true
		}
	}
	return false
}

// compareCells orders cells by row, then column.
func compareCells(a, b [2]int) int { return cmp.Or(a[0]-b[0], a[1]-b[1]) }
