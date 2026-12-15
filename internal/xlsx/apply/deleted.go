package apply

import (
	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// origins maps what a plan's ops see back to the input workbook, so
// that the result's deleted lists only what the input had, under the
// input's addresses (docs/contract.md §4): a sheet by its input name, a
// name by its input id, rows and columns by their input numbers. A
// sheet, name, table, row or column an earlier op of the plan made is
// left out when a later op deletes it.
//
// It needs nothing but what each op reports (ops.Env): sheet.add's
// Created, name.add's changed names, table.add's changed tables, the
// structural edits (Shifted) and the renames, in plan order.
type origins struct {
	// sheets maps a sheet's folded current name to its input name, or
	// to "" for a sheet the plan made. A sheet that is not in it has
	// its input name.
	sheets map[string]string
	// newNames are the folded ids of the defined names the plan made.
	newNames map[string]bool
	// newTables are the folded names of the tables the plan made
	// (table names are workbook-wide and do not follow sheet renames).
	newTables map[string]bool
	// edits are the structural edits made so far on each input sheet
	// (by folded input name), each in the frame it was made in.
	edits map[string][]formula.Edit
}

// newOrigins returns the tracker of a plan that has not run an op yet.
func newOrigins() *origins {
	return &origins{sheets: map[string]string{}, newNames: map[string]bool{}, newTables: map[string]bool{}, edits: map[string][]formula.Edit{}}
}

// sheet returns the input name of the sheet now called name, and false
// when the plan made it.
func (o *origins) sheet(name string) (string, bool) {
	in, ok := o.sheets[casefold.Simple(name)]
	if !ok {
		return name, true
	}
	return in, in != ""
}

// step takes what op name reported in env and returns its deleted
// addresses as the input had them (none for what the plan made), then
// records what the op made, its structural edits and its renames for
// the ops after it.
func (o *origins) step(name string, env *ops.Env) []string {
	var out []string
	var deletes []formula.Edit
	for _, e := range env.Shifted {
		if e.Kind == formula.DeleteRows || e.Kind == formula.DeleteCols {
			deletes = append(deletes, e)
		}
	}
	for _, d := range env.Deleted {
		ref, err := model.ParseRef(d)
		switch {
		case err != nil:
			out = append(out, d) // not a form this tracker models: as reported
		case ref.Kind == model.RefSheet:
			if in, ok := o.sheet(ref.Sheet); ok {
				out = append(out, model.SheetID(in))
			}
		case ref.Kind == model.RefName:
			if o.newNames[newNameKey(ref)] {
				continue
			}
			if ref.Sheet == "" {
				out = append(out, d)
			} else if in, ok := o.sheet(ref.Sheet); ok {
				out = append(out, model.NameID(in, ref.Name))
			}
		case ref.Kind == model.RefTable:
			if !o.newTables[casefold.Simple(ref.Name)] {
				out = append(out, d)
			}
		case len(deletes) > 0:
			e := deletes[0]
			deletes = deletes[1:]
			out = append(out, o.inputLines(e)...)
		default:
			out = append(out, d)
		}
	}
	for _, e := range env.Shifted {
		if in, ok := o.sheet(e.Sheet); ok {
			k := casefold.Simple(in)
			o.edits[k] = append(o.edits[k], e)
		}
	}
	if env.Created != "" {
		if ref, err := model.ParseRef(env.Created); err == nil && ref.Kind == model.RefSheet {
			o.sheets[casefold.Simple(ref.Sheet)] = ""
		}
	}
	for _, u := range env.Changed {
		// Only table.add reports a table unit, and only for a table it
		// made (an identical table already there writes and reports
		// nothing).
		if u.Kind != ops.UnitTable {
			continue
		}
		if ref, err := model.ParseRef(u.ID); err == nil && ref.Kind == model.RefTable {
			o.newTables[casefold.Simple(ref.Name)] = true
		}
	}
	if name == "name.add" {
		for _, u := range env.Changed {
			if u.Kind != ops.UnitName {
				continue
			}
			if ref, err := model.ParseRef(u.ID); err == nil && ref.Kind == model.RefName {
				o.newNames[newNameKey(ref)] = true
			}
		}
	}
	for _, rn := range env.Renamed {
		old, now := rn[0], rn[1]
		in, ok := o.sheet(old)
		if !ok {
			in = ""
		}
		delete(o.sheets, casefold.Simple(old))
		o.sheets[casefold.Simple(now)] = in
		for k := range o.newNames {
			ref, err := model.ParseRef(k)
			if err != nil || ref.Sheet == "" || casefold.Simple(ref.Sheet) != casefold.Simple(old) {
				continue
			}
			ref.Sheet = now
			delete(o.newNames, k)
			o.newNames[newNameKey(ref)] = true
		}
	}
	return out
}

// newNameKey is the key of the defined name ref in origins.newNames: its
// id, folded.
func newNameKey(ref model.Ref) string { return casefold.Simple(model.NameID(ref.Sheet, ref.Name)) }

// inputLines returns the rows or columns delete e removed, as the input
// numbered them: e's lines mapped back through the edits made before
// it on its sheet, without those an earlier insert made. They may come
// out as several runs (lines an earlier delete took lie between them).
// A sheet the plan made has none.
func (o *origins) inputLines(e formula.Edit) []string {
	in, ok := o.sheet(e.Sheet)
	if !ok {
		return nil
	}
	rows := e.Kind == formula.DeleteRows
	runs := [][2]int{{e.At, e.At + e.Count - 1}}
	prior := o.edits[casefold.Simple(in)]
	for i := len(prior) - 1; i >= 0 && len(runs) > 0; i-- {
		p := prior[i]
		if (p.Kind == formula.InsertRows || p.Kind == formula.DeleteRows) != rows {
			continue
		}
		runs = undo(runs, p)
	}
	out := make([]string, 0, len(runs))
	for _, r := range runs {
		if rows {
			out = append(out, model.Rows(in, r[0], r[1]))
		} else {
			out = append(out, model.Cols(in, r[0], r[1]))
		}
	}
	return out
}

// undo maps runs of lines (first, last; 1-based, ascending, disjoint)
// from the frame after edit p to the frame before it: an insert's lines
// go (they were not there before it) and the lines after them move
// back; after a delete, the lines from its index on move forward past
// what it took, which splits a run across it.
func undo(runs [][2]int, p formula.Edit) [][2]int {
	insert := p.Kind == formula.InsertRows || p.Kind == formula.InsertCols
	var out [][2]int
	add := func(a, b int) {
		if a > b {
			return
		}
		if n := len(out); n > 0 && out[n-1][1]+1 == a {
			out[n-1][1] = b
			return
		}
		out = append(out, [2]int{a, b})
	}
	for _, r := range runs {
		a, b := r[0], r[1]
		add(a, min(b, p.At-1))
		if insert {
			add(max(a, p.At+p.Count)-p.Count, b-p.Count)
		} else {
			add(max(a, p.At)+p.Count, b+p.Count)
		}
	}
	return out
}
