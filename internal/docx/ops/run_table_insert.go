package ops

import (
	"slices"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// InsertTable is table.insert (docxdriver's insert_table).
type InsertTable struct {
	At       ParagraphAddress `json:"at"`
	Position InsertPosition   `json:"position"`
	Rows     Whole            `json:"rows"`
	Columns  Whole            `json:"columns"`
	Cells    *[][]string      `json:"cells" default:"null" chars:"xml"`
	Alias    *string          `json:"as" default:"null"`
}

// opTableInsert is table.insert's entry in the operation table.
var opTableInsert = OpDef{
	Name: "table.insert", New: func() Spec { return &InsertTable{} },
	Rules: insertTableRules, TrackGuards: []string{"inserting after the last block of a table cell"},
}

// onlyMarkers reports whether no block follows in the cell from ref, its
// next element, on: only markers (bookmark ends, range ends) or nothing.
func onlyMarkers(ref *tree.Node) bool {
	for n := ref; n != nil; n = model.NextElement(n) {
		if !slices.ContainsFunc(model.BodyMilestones, func(l string) bool { return model.IsW(n, l) }) {
			return false
		}
	}
	return true
}

// Run inserts a rows x columns table before or after a paragraph of the
// body or of a table cell (table_structure.rs insert), its cells filled
// row by row with the inline content of cells (the build lowering,
// build.NewTable and build.Inline). Every cell paragraph gets its id at
// once, so later operations address it; with `as`, "$as" names the table
// (and "$as/row:N/cell:M" its cells) and "$as_rNcM" the paragraph of row N
// column M. Tracked, every row is a row insertion and every cell's
// content an insertion, as Word writes an inserted table. A table that
// would end a cell needs a paragraph after it: direct mode adds one;
// track mode refuses, since rejecting could not take it away. A
// section-break paragraph is refused as the anchor.
func (o *InsertTable) Run(env *Env) error {
	part, _, err := env.Main()
	if err != nil {
		return err
	}
	p, id, err := env.bodyParagraph(o.At, "table.insert")
	if err != nil {
		return err
	}
	if ppr := model.ChildW(p, "pPr"); ppr != nil && model.ChildW(ppr, "sectPr") != nil {
		return reject("operation_failed", "at", "paragraph %s ends a section: a table cannot be inserted at a section-boundary paragraph", id)
	}
	c := p.Parent()
	if c == nil || !model.IsW(c, "body") && !model.IsW(c, "tc") {
		return reject("operation_failed", "at", "paragraph %s is not a paragraph of the body or of a table cell", id)
	}
	rows, cols := o.Rows.Int(), o.Columns.Int()
	contents := make([]paragraphHTML, rows*cols)
	if o.Cells != nil {
		for r, row := range *o.Cells {
			for k, s := range row {
				var err error
				if contents[r*cols+k], err = cellHTML(s, cellField(r, k)); err != nil {
					return err
				}
			}
		}
	}
	reg := env.WS.Registry()
	before := o.Position == "before"
	ref := p
	if !before {
		ref = model.NextElement(reg.InsertAfter(p))
	}
	endsCell := model.IsW(c, "tc") && onlyMarkers(ref)
	if endsCell && env.Mode == ModeTrack {
		return reject("refused_in_mode", "", "table.insert cannot be tracked as the last block of a table cell: the cell needs a new paragraph after it, which rejecting cannot take away; insert before the paragraph or use a change_mode direct plan")
	}
	if o.Alias != nil {
		if err := env.cellAliasesFree("table", *o.Alias, rows, cols); err != nil {
			return err
		}
	}
	anchor, err := env.WS.Core().Range(part, "table.insert at "+id, p, p)
	if err != nil {
		return err
	}
	tbl, paras, err := build.NewTable(anchor, c, rows, cols)
	if err != nil {
		return err
	}
	if err := anchor.PlaceAt(c, tbl, ref); err != nil {
		return err
	}
	if !before {
		reg.NoteInsertedAfter(p, tbl)
	}
	h, err := env.WS.Core().Range(part, "table.insert at "+id, tbl, tbl)
	if err != nil {
		return err
	}
	if endsCell {
		if err := appendParagraph(env, anchor, c); err != nil {
			return err
		}
	}
	ids, err := env.cellIDs(h, part, paras)
	if err != nil {
		return err
	}
	opt := env.cellOptions()
	var groups [][]*tree.Node
	for i, cp := range paras {
		g, err := fillCell(h, cp, contents[i], opt, cellField(i/cols, i%cols))
		if err != nil {
			return err
		}
		groups = append(groups, g...)
	}
	if env.Mode == ModeTrack {
		for _, tr := range tableRows(tbl) {
			if _, err := env.Rev.MarkRow(h, tr, "ins"); err != nil {
				return err
			}
		}
		for _, g := range groups {
			if _, err := env.Rev.Insert(h, g); err != nil {
				return err
			}
		}
	}
	if err := env.refreshTables(); err != nil {
		return err
	}
	if o.Alias != nil {
		if err := reg.BindTable(*o.Alias, tbl); err != nil {
			return reject("invalid_operation", "as", "%s", err.Error())
		}
		return env.nameCells(*o.Alias, ids, cols)
	}
	return nil
}

// cellField is the plan path of one cell's html.
func cellField(r, c int) string { return "cells[" + strconv.Itoa(r) + "][" + strconv.Itoa(c) + "]" }
