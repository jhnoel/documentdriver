package ops

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// InsertColumns is column.insert (docxdriver's edit_table).
type InsertColumns struct {
	At       string         `json:"at"`
	Position InsertPosition `json:"position"`
	Count    Whole          `json:"count" default:"1"`
	Cells    *[]string      `json:"cells" default:"null" chars:"xml"`
	Alias    *string        `json:"as" default:"null"`
}

// opColumnInsert is column.insert's entry in the operation table.
var opColumnInsert = OpDef{
	Name: "column.insert", New: func() Spec { return &InsertColumns{Count: 1} },
	Rules: insertColumnsRules,
	Track: DirectOnly, Direct: OnlyDirect, TrackGuards: refusedInTrack,
}

// refuseTracked is the refusal of an operation Word records no revision
// for, in track mode.
func (env *Env) refuseTracked(op string) error {
	if env.Mode != ModeTrack {
		return nil
	}
	return reject("refused_in_mode", "", "%s cannot be tracked: Word tracks inserted and deleted rows, not column or cell-merge changes; use a change_mode direct plan", op)
}

// gridColumn resolves a column address against a plain grid of width
// columns: the 0-based column, and the grid's w:gridCol elements, which
// must match the rows.
func gridColumn(t *tableTarget, g *tableGrid, width int) (int, error) {
	if t.column == 0 || t.row != nil {
		return 0, reject("not_found", "at", "%s does not name a column", t.at)
	}
	if t.column > width {
		return 0, reject("not_found", "at", "%s is out of range: the table has %d columns", t.at, width)
	}
	if g.grid == nil {
		return 0, reject("operation_failed", "at", "%s: the table has no grid (w:tblGrid)", t.at)
	}
	if err := gridFits(t.at, g, width); err != nil {
		return 0, err
	}
	return t.column - 1, nil
}

// gridFits refuses an edit at at of a table whose rows have another width
// than its grid: a new row or column like its neighbour would not span
// the grid.
func gridFits(at string, g *tableGrid, width int) error {
	if len(g.cols) != width {
		return reject("operation_failed", "at", "%s: the table grid has %d columns and its rows %d", at, len(g.cols), width)
	}
	return nil
}

// Run inserts count columns before or after a grid column of a plain
// grid (table_structure.rs edit, insert_columns): each row gets empty
// cells like its cell in that column, and the grid copies of its
// w:gridCol. cells fills the one new column. Direct only. With `as`,
// "$as/row:N/cell:M" names the new cells (M counting the new cells of row
// N) and "$as_rNcM" the cell's paragraph.
func (o *InsertColumns) Run(env *Env) error {
	if err := env.refuseTracked("column.insert"); err != nil {
		return err
	}
	t, err := env.resolveTable(o.At)
	if err != nil {
		return err
	}
	if err := env.guardTable(t.table, o.At); err != nil {
		return err
	}
	g, width, err := regularTable(t.table, o.At)
	if err != nil {
		return err
	}
	col, err := gridColumn(t, g, width)
	if err != nil {
		return err
	}
	if width+o.Count.Int() > structuralLimit {
		return reject("operation_failed", "count", "the table would have more than %d columns", structuralLimit)
	}
	contents, err := lineHTML(o.Cells, "column", len(g.rows))
	if err != nil {
		return err
	}
	if o.Alias != nil {
		if err := env.cellAliasesFree("column", *o.Alias, len(g.rows), o.Count.Int()); err != nil {
			return err
		}
	}
	h, main, err := env.tableRegion(t.table, o.At)
	if err != nil {
		return err
	}
	bound := map[string]*tree.Node{}
	place := func(anchor *tree.Node, build func() (*tree.Node, error)) ([]*tree.Node, error) {
		var made []*tree.Node
		cursor := anchor
		for range o.Count.Int() {
			n, err := build()
			if err != nil {
				return nil, err
			}
			pos := core.Before(anchor)
			if o.Position == "after" {
				pos = core.JustAfter(cursor)
			}
			if err := env.WS.Core().Insert(main, pos, n, nil); err != nil {
				return nil, err
			}
			cursor = n
			made = append(made, n)
		}
		return made, nil
	}
	var paras []*tree.Node
	for ri, r := range g.rows {
		anchor := r.cells[col].tc
		made, err := place(anchor, func() (*tree.Node, error) { return blankCell(env, anchor) })
		if err != nil {
			return err
		}
		for ci, c := range made {
			bound["row:"+strconv.Itoa(ri+1)+"/cell:"+strconv.Itoa(ci+1)] = c
			paras = append(paras, model.ChildW(c, "p"))
		}
	}
	var ids []string
	if o.Alias != nil {
		if ids, err = env.cellIDs(h, main, paras); err != nil {
			return err
		}
	}
	if _, err := env.fillLine(h, paras, contents); err != nil {
		return err
	}
	gc := g.cols[col]
	if _, err := place(gc, func() (*tree.Node, error) { return env.WS.Core().Copy(gc) }); err != nil {
		return err
	}
	if err := env.refreshTables(); err != nil {
		return err
	}
	if err := env.bindInserted(o.Alias, bound); err != nil || o.Alias == nil {
		return err
	}
	return env.nameCells(*o.Alias, ids, o.Count.Int())
}
