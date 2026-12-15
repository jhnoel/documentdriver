package apply

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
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
	// renamed are the input addresses a sheet.rename took away (the
	// sheet's and its scoped names'): outputLacks keeps them unless the
	// output spells them exactly (ruling C14; a case-only rename lists
	// the old address, as vsdx does for layers, D3).
	renamed map[string]bool
}

// newOrigins returns the tracker of a plan that has not run an op yet.
func newOrigins() *origins {
	return &origins{sheets: map[string]string{}, newNames: map[string]bool{}, newTables: map[string]bool{}, edits: map[string][]formula.Edit{}, renamed: map[string]bool{}}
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

// sheetTables returns the tables on the sheet now called name that the
// plan did not make, in read's order (the sheet's relationships), as
// table addresses: what goes with the sheet when sheet.delete deletes
// it, taken before it runs. A sheet whose tables cannot be listed has
// none here: sheet.delete lists them with the same call and refuses on
// its error, so no result is built from such a sheet.
func (o *origins) sheetTables(ws *edit.Workspace, name string) []string {
	refs, err := ws.Tables(name)
	if err != nil {
		return nil
	}
	var out []string
	for _, t := range refs {
		if !o.newTables[casefold.Simple(t.Name)] {
			out = append(out, model.TableID(t.Name))
		}
	}
	return out
}

// step takes what op name reported in env and returns its deleted
// addresses as the input had them (none for what the plan made), then
// records what the op made, its structural edits and its renames for
// the ops after it. tables are the input tables on a sheet the op
// deletes (sheetTables, taken before it ran): they follow the sheet's
// address, before its names. A sheet the op renamed lists its input
// address and those of its scoped names, in read's order (ruling C14):
// they no longer resolve unless a later op makes them again
// (outputLacks).
func (o *origins) step(name string, env *ops.Env, tables []string) ([]string, error) {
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
				out = append(out, tables...)
				tables = nil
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
		// table.add reports a table unit only for a table it made (an
		// identical table already there writes and reports nothing); the
		// structural ops and sheet.rename report input tables they moved.
		if name != "table.add" || u.Kind != ops.UnitTable {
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
		if ok {
			gone, err := o.renamedAway(env.WS, in, old, now)
			if err != nil {
				return nil, err
			}
			out = append(out, gone...)
		} else {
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
	return out, nil
}

// outputLacks returns deleted without the sheet, table and name
// addresses that resolve in ws at the end of the plan (R1: deleted is
// what resolved in the input and does not in the output; an address
// deleted and made again is not listed). Rows and columns are
// positions, not names, and stay as origins mapped them. Each address
// is listed once already (origins drops a delete of what the plan made
// again; a rename and a later delete of the same sheet both list it,
// and the later entry is kept). The end state is read only for the
// kinds deleted holds. An address in renamed (one a sheet.rename took
// away) is left out only when the output spells its sheet exactly as
// it does (ruling C14: a case-only rename lists the old address).
//
// remade are the unitKeys of the addresses it leaves out: made again
// after their delete, they are in changed only if they read differently
// (dropUnread).
func outputLacks(ws *edit.Workspace, deleted []string, renamed map[string]bool) (out []string, remade map[string]bool, err error) {
	deleted = lastOnce(deleted)
	keys := make([]string, len(deleted))
	// exact are the keys of the renamed addresses, sheet not folded.
	exact := make([]string, len(deleted))
	kinds := map[model.RefKind]bool{}
	for i, d := range deleted {
		if ref, err := model.ParseRef(d); err == nil {
			switch ref.Kind {
			case model.RefSheet, model.RefTable, model.RefName:
				keys[i] = unitKey(ref.Kind, ref.Sheet, ref.Name)
				if renamed[d] {
					exact[i] = exactKey(ref.Kind, ref.Sheet, ref.Name)
				}
				kinds[ref.Kind] = true
			}
		}
	}
	if len(kinds) == 0 {
		return deleted, nil, nil
	}
	have := map[string]bool{}
	if kinds[model.RefSheet] {
		for _, s := range ws.Sheets() {
			have[unitKey(model.RefSheet, s.Name, "")] = true
			have[exactKey(model.RefSheet, s.Name, "")] = true
		}
	}
	if kinds[model.RefTable] {
		for _, s := range ws.Sheets() {
			ts, err := ws.Tables(s.Name)
			if err != nil {
				// No op can have made a table on a sheet whose
				// relationships cannot be read (table.add needs them).
				continue
			}
			for _, t := range ts {
				have[unitKey(model.RefTable, "", t.Name)] = true
			}
		}
	}
	if kinds[model.RefName] {
		ns, err := ws.DefinedNames()
		if err != nil {
			return nil, nil, err
		}
		for _, n := range ns {
			if n.Sheet == "" && n.LocalID >= 0 {
				continue // a scope naming no sheet: no address reaches it
			}
			have[unitKey(model.RefName, n.Sheet, n.Name)] = true
			have[exactKey(model.RefName, n.Sheet, n.Name)] = true
		}
	}
	out = make([]string, 0, len(deleted))
	remade = map[string]bool{}
	for i, d := range deleted {
		if (exact[i] == "" && have[keys[i]]) || (exact[i] != "" && have[exact[i]]) {
			remade[keys[i]] = true
			continue
		}
		out = append(out, d)
	}
	return out, remade, nil
}

// unitKey is the key outputLacks compares a sheet, table or name by:
// its kind and the simple case folds of its sheet and name (a sheet's
// name is its sheet; a table has no sheet; a name's sheet is "" for
// workbook scope), so quoting and case do not tell two spellings apart.
func unitKey(kind model.RefKind, sheet, name string) string {
	return string(rune('0'+kind)) + "\x00" + casefold.Simple(sheet) + "\x00" + casefold.Simple(name)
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

// renamedAway returns the input addresses a rename of the sheet old to
// now took away, and records them in o.renamed: the sheet's (in, its
// input name) and those of the names scoped to it that the plan did not
// make, in read's order, under the input name.
func (o *origins) renamedAway(ws *edit.Workspace, in, old, now string) ([]string, error) {
	out := []string{model.SheetID(in)}
	ns, err := ws.DefinedNames()
	if err != nil {
		return nil, err
	}
	for _, n := range ns {
		if n.Sheet == "" || !strings.EqualFold(n.Sheet, now) || o.newNames[casefold.Simple(model.NameID(old, n.Name))] {
			continue
		}
		out = append(out, model.NameID(in, n.Name))
	}
	for _, a := range out {
		o.renamed[a] = true
	}
	return out, nil
}

// exactKey is unitKey with the sheet as spelled: the key a renamed
// address is compared by (outputLacks). The "\x01" keeps it apart from
// every unitKey.
func exactKey(kind model.RefKind, sheet, name string) string {
	return "\x01" + string(rune('0'+kind)) + "\x00" + sheet + "\x00" + casefold.Simple(name)
}

// lastOnce returns addresses with each listed once, at its last place:
// a sheet renamed and then deleted is listed by both ops, and the
// delete's entry (the sheet, then its tables and names) is kept.
func lastOnce(addresses []string) []string {
	last := make(map[string]int, len(addresses))
	for i, a := range addresses {
		last[a] = i
	}
	if len(last) == len(addresses) {
		return addresses
	}
	out := make([]string, 0, len(last))
	for i, a := range addresses {
		if last[a] == i {
			out = append(out, a)
		}
	}
	return out
}
