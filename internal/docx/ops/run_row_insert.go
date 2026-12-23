package ops

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// InsertRows is row.insert (docxdriver's edit_table).
type InsertRows struct {
	At       string         `json:"at"`
	Position InsertPosition `json:"position"`
	Count    Whole          `json:"count" default:"1"`
	Cells    *[]string      `json:"cells" default:"null" chars:"xml"`
	Alias    *string        `json:"as" default:"null"`
}

// opRowInsert is row.insert's entry in the operation table.
var opRowInsert = OpDef{
	Name: "row.insert", New: func() Spec { return &InsertRows{Count: 1} },
	Rules: insertRowsRules,
}

// Run inserts count rows before or after a row of a plain grid
// (table_structure.rs edit, insert_rows): each new row has the row's
// properties and an empty cell like each of its cells. Tracked, each is a
// tracked row insertion (w:trPr/w:ins), and so is the content that cells
// gives the one new row. With `as`, "$as/row:N" and "$as/row:N/cell:M"
// name the new rows and cells, and "$as_rNcM" the cell's paragraph.
func (o *InsertRows) Run(env *Env) error {
	t, err := env.resolveTable(o.At)
	if err != nil {
		return err
	}
	if t.row == nil || t.cell != nil {
		return reject("not_found", "at", "%s does not name a row", o.At)
	}
	if err := env.guardTable(t.table, o.At); err != nil {
		return err
	}
	g, width, err := regularTable(t.table, o.At)
	if err != nil {
		return err
	}
	if len(g.cols) > 0 {
		if err := gridFits(o.At, g, width); err != nil {
			return err
		}
	}
	if len(g.rows)+o.Count.Int() > structuralLimit {
		return reject("operation_failed", "count", "the table would have more than %d rows", structuralLimit)
	}
	contents, err := lineHTML(o.Cells, "row", width)
	if err != nil {
		return err
	}
	if o.Alias != nil {
		if err := env.cellAliasesFree("row", *o.Alias, o.Count.Int(), width); err != nil {
			return err
		}
	}
	h, main, err := env.tableRegion(t.table, o.At)
	if err != nil {
		return err
	}
	bound := map[string]*tree.Node{}
	var paras []*tree.Node
	cursor := t.row
	for i := range o.Count.Int() {
		r, cells, err := blankRow(env, t.row, width)
		if err != nil {
			return err
		}
		pos := core.Before(t.row)
		if o.Position == "after" {
			pos = core.JustAfter(cursor)
		}
		if err := env.WS.Core().Insert(main, pos, r, nil); err != nil {
			return err
		}
		cursor = r
		if env.Mode == ModeTrack {
			if _, err := env.Rev.MarkRow(h, r, "ins"); err != nil {
				return err
			}
		}
		n := "row:" + strconv.Itoa(i+1)
		bound[n] = r
		for ci, c := range cells {
			bound[n+"/cell:"+strconv.Itoa(ci+1)] = c
			paras = append(paras, model.ChildW(c, "p"))
		}
	}
	var ids []string
	if o.Alias != nil {
		if ids, err = env.cellIDs(h, main, paras); err != nil {
			return err
		}
	}
	groups, err := env.fillLine(h, paras, contents)
	if err != nil {
		return err
	}
	if env.Mode == ModeTrack {
		for _, g := range groups {
			if _, err := env.Rev.Insert(h, g); err != nil {
				return err
			}
		}
	}
	if err := env.refreshTables(); err != nil {
		return err
	}
	if err := env.bindInserted(o.Alias, bound); err != nil || o.Alias == nil {
		return err
	}
	return env.nameCells(*o.Alias, ids, width)
}
