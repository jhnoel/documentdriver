package ops

import (
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// renumberPageLayers writes want as the layers of page, renumbered:
// the layer at place i of want gets index i (a kept layer moves from
// its stored index, a new layer takes its place), the Layer rows are
// stored in that order, removed layers are deleted, and every
// membership of the page that names a renumbered or deleted layer is
// rewritten (renumberMembers). Every refusal is found before anything
// is written.
func renumberPageLayers(ws *edit.Workspace, r *inherit.Resolver, page string, st *pageLayerState, want []LayerSpec, byIndex map[int]int, removed []inherit.Layer) error {
	to := map[int]int{} // stored index -> new index
	for i, l := range want {
		if l.Index != nil {
			to[*l.Index] = i
		}
	}
	gone := map[int]bool{}
	for _, l := range removed {
		gone[l.Index] = true
	}
	edits, err := layerEdits(ws.Doc(), page, st, want, byIndex, func(i int) int { return i })
	if err != nil {
		return err
	}
	writes, err := memberRewrites(ws, r, page, to, gone, len(want))
	if err != nil {
		return err
	}
	// Removals and cell edits name rows by their stored index; the
	// rows are then renumbered, and new rows, whose indices only the
	// renumbered rows leave free, are added and put in place.
	var first, added []edit.LayerEdit
	for _, l := range removed {
		first = append(first, edit.LayerEdit{IX: l.Index, Remove: true})
	}
	for _, e := range edits {
		if e.New {
			added = append(added, e)
		} else {
			first = append(first, e)
		}
	}
	if err := ws.SetLayers(page, first); err != nil {
		return err
	}
	if err := ws.RenumberLayers(page, to); err != nil {
		return err
	}
	if len(added) > 0 {
		if err := ws.SetLayers(page, added); err != nil {
			return err
		}
		if err := ws.RenumberLayers(page, nil); err != nil {
			return err
		}
	}
	return writeMembers(ws, writes)
}

// memberWrite is one LayerMember value to store on a shape.
type memberWrite struct {
	addr, value string
}

// memberRewrites returns the LayerMember values that keep every
// object of page on the same layers when the layers' indices change
// as to says (stored index -> new index) and the layers in gone are
// deleted: each index token is mapped, a token of a deleted layer is
// dropped, and other tokens are kept. Only objects whose value
// changes are listed. Refused at layers, operation_failed, and
// checked over the whole page before any write: an object naming an
// index with no layer row that is below below (renumbering would
// make it name another layer); objects whose membership comes from
// their master (rewriting it would store it on each object, pinning
// an inherited value; up to ten named); an object's own LayerMember
// bound to a formula (the formula refusal form); a container, list or
// callout (shapeRefusal).
func memberRewrites(ws *edit.Workspace, r *inherit.Resolver, page string, to map[int]int, gone map[int]bool, below int) ([]memberWrite, error) {
	a, err := vsd.Parse(page)
	if err != nil {
		return nil, err
	}
	_, root, err := pageContents(ws, a)
	if err != nil {
		return nil, err
	}
	var (
		writes    []memberWrite
		inherited []string
		refusal   error
	)
	walkPageShapes(root, page, func(addr string, n *tree.Node) {
		if refusal != nil {
			return
		}
		sh := textShapeOf(n)
		cell, origin, ok := r.Cell(sh, sheet.ShapeCell(vsd.CellLayerMember))
		if !ok {
			return
		}
		value, changed, dangling := renumberedMember(cell.V, to, gone)
		if dangling >= 0 && dangling < below {
			e := cli.Errorf(cli.CodeOperationFailed, "layers", "%s names layer index %d, which has no layer row: renumbering %s's layers would make it name another layer", addr, dangling, page)
			e.Hint = "keep the layers' order and delete only the last layers, or set the object's layers first (object.set layers)"
			refusal = e
			return
		}
		if !changed {
			return
		}
		switch {
		case origin != inherit.Local && origin != inherit.Inherited:
			inherited = append(inherited, addr)
			return
		case cell.HasF && cell.F != vsd.FormulaInherited && cell.F != vsd.FormulaNone:
			refusal = formulaRefusal(addr, "layers", []formulaCell{{name: vsd.CellLayerMember, formula: cell.F}})
			return
		}
		if err := shapeRefusal(r, sh, addr, "layers", false); err != nil {
			refusal = err
			return
		}
		writes = append(writes, memberWrite{addr, value})
	})
	if refusal != nil {
		return nil, refusal
	}
	if len(inherited) > 0 {
		shown := inherited[:min(len(inherited), 10)]
		more := ""
		if len(inherited) > len(shown) {
			more = " and " + strconv.Itoa(len(inherited)-len(shown)) + " more"
		}
		e := cli.Errorf(cli.CodeOperationFailed, "layers", "%s%s take their layers from their masters: renumbering %s's layers would store a membership on each object", strings.Join(shown, ", "), more, page)
		e.Hint = "set those objects' layers first (object.set layers stores them on the object)"
		return nil, e
	}
	return writes, nil
}

// renumberedMember returns the LayerMember value v with each index
// token mapped through to, the tokens of layers in gone dropped and
// other tokens kept, ";"-joined, and whether it differs from v's
// tokens. Dangling is the first index token that names no layer (in
// neither to nor gone), -1 when there is none.
func renumberedMember(v string, to map[int]int, gone map[int]bool) (value string, changed bool, dangling int) {
	dangling = -1
	var b strings.Builder
	sep := ""
	for tok := range inherit.MemberTokens(v) {
		ix, ok := inherit.MemberIndex(tok)
		switch {
		case !ok:
		case gone[ix]:
			changed = true
			continue
		default:
			if nx, ok := to[ix]; ok {
				if nx != ix {
					changed = true
					tok = strconv.Itoa(nx)
				}
			} else if dangling < 0 {
				dangling = ix
			}
		}
		b.WriteString(sep)
		b.WriteString(tok)
		sep = ";"
	}
	return b.String(), changed, dangling
}

// writeMembers stores each write's value as its shape's own
// LayerMember.
func writeMembers(ws *edit.Workspace, writes []memberWrite) error {
	for _, w := range writes {
		if err := ws.SetCells(w.addr, []edit.Cell{{N: vsd.CellLayerMember, V: w.value}}); err != nil {
			return err
		}
	}
	return nil
}
