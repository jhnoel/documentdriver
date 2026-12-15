package ops

import (
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// TableAdd is table.add.
type TableAdd struct {
	At     RangeAddress `json:"at" doc:"The table's range, its header row first: Budget!A1:D10."`
	Name   string       `json:"name" doc:"The table's name, unique in the workbook among tables and defined names (ignoring case): starts with a letter, _ or \\; letters, digits, _ and . after; not a cell reference; at most 255 characters."`
	Header *bool        `json:"header" doc:"The first row holds the column names (default true): each header cell holds text, not empty, no two the same ignoring case. false: the table has no header row and its columns are named Column1, Column2, ..."`
	Style  *string      `json:"style" doc:"The table style's name: the workbook's default table style, one of its own table styles, or one another table of the workbook uses (the built-in styles are not listed in the tool yet). Left out: the workbook's default table style, or none when the workbook names none."`
}

// opTableAdd is table.add's entry in the operation table.
var opTableAdd = OpDef{
	Name: "table.add", New: func() Spec { return &TableAdd{} },
	Summary: "Makes a range an Excel table (a ListObject) with a header row of column names and a filter on it, as Excel's Format as Table does. The cells' values and formats are not changed.",
	Rules:   tableAddRules,
	Refuses: []string{
		"a name another table or a defined name has (ignoring case)",
		"a range that overlaps a table, merged cells, the sheet's filter, an array formula, a data table or a pivot table",
		"a header cell that is empty, holds a number, a boolean, an error, a date or a formula, or repeats another's name (ignoring case)",
		"a style the workbook does not name (its default table style, its own table styles and those its tables use)",
		"a sheet other than a worksheet, and a Strict workbook",
	},
}

// Run adds the table. A table with the name (ignoring case) at the same
// range of the same sheet, with the same header setting (and the same
// style when one is given) is already there: nothing is written. Then,
// before anything is written:
//
//   - not_found: the sheet; operation_failed at at: a sheet that is
//     not a worksheet, a Strict workbook, a range meeting another table
//     (detail the table), merged cells (detail "merged cells A1:B2"),
//     the sheet's filter (detail "auto_filter Budget!A1:C10"), a
//     multi-cell array formula or data table, or a pivot table's
//     location; a header cell CheckHeaders refuses (detail
//     "header Budget!B1"); operation_failed at name: another table or
//     a defined name with the name, ignoring case (detail "table T" or
//     "name T"); operation_failed at style: a style tableStyleNames
//     does not list; unreadable_target at at: a mergeCells, autoFilter
//     or pivot table the checks cannot read.
//   - The table part (TableXML; its id one past the largest id of the
//     package's table parts) is added beside the sheet with its
//     relationship (Sheet.AddTablePart), and the sheet's tableParts
//     gets its tablePart (TablePartsAdd).
//   - Changed: the table, as read lists it.
func (o *TableAdd) Run(env *Env) error {
	a := o.At
	header := o.Header == nil || *o.Header
	ref, ok := env.WS.SheetRef(a.Sheet)
	if !ok {
		return Refuse(cli.CodeNotFound, "at", "the workbook has no sheet %s", a.Sheet)
	}
	if ref.Kind != edit.KindWorksheet {
		return Refuse(cli.CodeOperationFailed, "at", "%s is not a worksheet; tables are on worksheets", model.SheetID(ref.Name))
	}
	s, err := env.Sheet(ref.Name, "at")
	if err != nil {
		return err
	}
	box := sheet.Box{R1: a.R1, C1: a.C1, R2: a.R2, C2: a.C2}
	book, err := surveyTables(env)
	if err != nil {
		return err
	}
	for _, t := range book.tables {
		if !strings.EqualFold(t.Name, o.Name) {
			continue
		}
		r1, c1, r2, c2 := t.Ref.Bounds()
		same := strings.EqualFold(t.Sheet, ref.Name) && (sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}) == box &&
			(t.HeaderRows == 1) == header && (o.Style == nil || *o.Style == book.styles[t.Part])
		if same {
			return nil
		}
		return &Rejection{Code: cli.CodeOperationFailed, Field: "name", Msg: "a table named " + t.Name + " exists (" + model.Area(t.Sheet, r1, c1, r2, c2) + "); table names are unique in the workbook, ignoring case", Detail: "table " + t.Name}
	}
	names, err := env.WS.DefinedNames()
	if err != nil {
		return FromEdit(err, "name")
	}
	for _, n := range names {
		if strings.EqualFold(n.Name, o.Name) {
			return &Rejection{Code: cli.CodeOperationFailed, Field: "name", Msg: "the defined name " + model.NameID(n.Sheet, n.Name) + " has the name; a table's name is unique among defined names, ignoring case", Detail: "name " + n.Name}
		}
	}
	if s.Strict() {
		return Refuse(cli.CodeOperationFailed, "at", "the tool does not add table parts to a Strict workbook")
	}
	if err := tableRoom(env, s, box, book); err != nil {
		return err
	}
	style := ""
	allowed, def, err := tableStyleNames(env, book)
	if err != nil {
		return err
	}
	switch {
	case o.Style != nil:
		i := slices.IndexFunc(allowed, func(n string) bool { return strings.EqualFold(n, *o.Style) })
		if i < 0 {
			list := "none"
			if len(allowed) > 0 {
				list = strings.Join(allowed, ", ")
			}
			return &Rejection{Code: cli.CodeOperationFailed, Field: "style", Msg: "the workbook does not name the table style " + *o.Style + "; the styles it names: " + list, Detail: "style " + *o.Style}
		}
		style = allowed[i]
	default:
		style = def
	}
	var cols []string
	if header {
		if cols, err = headerNames(env, s, box); err != nil {
			return err
		}
	} else {
		cols = GeneratedColumns(box.C2 - box.C1 + 1)
	}
	text, err := TableXML(TableSpec{NS: s.Namespace(), ID: book.maxID + 1, Name: o.Name, Box: box, Header: header, Columns: cols, Style: style})
	if err != nil {
		return Refuse(cli.CodeOperationFailed, "at", "the table cannot be written: %v", err)
	}
	_, rid, err := s.AddTablePart(text)
	if err != nil {
		return err
	}
	cur, _, err := s.Element("tableParts")
	if err != nil {
		return FromEdit(err, "at")
	}
	out, err := TablePartsAdd(cur, s.Prefix(), "<w"+s.RootDeclarations()+">", rid)
	if err != nil {
		return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " cannot be edited safely", Detail: "its tableParts cannot be read: " + err.Error()}
	}
	if err := s.SetElement("tableParts", out); err != nil {
		return err
	}
	env.ChangedTable(s.Name(), o.Name)
	return nil
}

// bookTables is what table.add and table.delete read of the workbook's
// tables: every table of every worksheet (edit.Workspace.Tables), the
// largest table@id of the package's table parts (0 for none), and each
// table part's tableStyleInfo@name.
type bookTables struct {
	tables []edit.TableRef
	maxID  int
	styles map[string]string
}

// surveyTables reads the workbook's tables. A worksheet whose
// relationships cannot be read is unreadable_target at at (a table on
// it could have the name); a table part that does not parse is left
// out (contract section 10: its id and name are the input's defect).
func surveyTables(env *Env) (bookTables, error) {
	b := bookTables{styles: map[string]string{}}
	for _, sr := range env.WS.Sheets() {
		if sr.Kind != edit.KindWorksheet || sr.Part == "" {
			continue
		}
		ts, err := env.WS.Tables(sr.Name)
		if err != nil {
			return b, FromEdit(err, "at")
		}
		b.tables = append(b.tables, ts...)
	}
	parts, err := env.WS.PartsOfType(tableContentType)
	if err != nil {
		return b, err
	}
	for _, p := range parts {
		doc, err := env.WS.SmallTree(p)
		if err != nil || doc.Root() == nil {
			continue
		}
		root := doc.Root()
		if v, ok := root.Attr("id"); ok {
			if n, ok := sml.ParseIndex(v); ok {
				b.maxID = max(b.maxID, n)
			}
		}
		if si := root.Child(root.Space(), "tableStyleInfo"); si != nil {
			if v, ok := si.Attr("name"); ok {
				b.styles[p] = v
			}
		}
	}
	return b, nil
}

// tableRoom refuses a new table on s at box when the range meets
// another table of the sheet, merged cells, the sheet's filter, a
// multi-cell array formula or data table, or a pivot table's location.
func tableRoom(env *Env, s *edit.Sheet, box sheet.Box, book bookTables) error {
	refuse := func(msg, detail string) error {
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "the range " + msg, Detail: detail}
	}
	for _, t := range book.tables {
		r1, c1, r2, c2 := t.Ref.Bounds()
		if strings.EqualFold(t.Sheet, s.Name()) && box.Meets(sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}) {
			return refuse("overlaps the table "+t.Name, "table "+t.Name)
		}
	}
	if xml, present, err := s.Element("mergeCells"); err != nil {
		return FromEdit(err, "at")
	} else if present {
		list, err := sheet.Merges(xml)
		if err != nil {
			return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " cannot be edited safely", Detail: "its mergeCells cannot be read: " + err.Error()}
		}
		for _, m := range list.Cells {
			r1, c1, r2, c2 := m.Area.Bounds()
			if box.Meets(sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}) {
				return refuse("overlaps merged cells "+model.Area(s.Name(), r1, c1, r2, c2)+"; a table has none", "merged cells "+model.Area(s.Name(), r1, c1, r2, c2))
			}
		}
	}
	_, f, present, err := sheetAutoFilter(s)
	if err != nil {
		return err
	}
	if present && (!f.RefOK || box.Meets(f.Box)) {
		at := filterAt(s.Name(), f)
		return refuse("overlaps the sheet's filter at "+at+"; a table has a filter of its own (range.delete_auto_filter removes the sheet's)", "auto_filter "+at)
	}
	for _, an := range s.Index().Anchors() {
		r1, c1, r2, c2 := an.Ref.Bounds()
		if (r1 != r2 || c1 != c2) && box.Meets(sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}) {
			kind := "an array formula"
			if an.Type == sheet.DataTable {
				kind = "a data table"
			}
			return refuse("overlaps "+kind+" at "+model.Area(s.Name(), r1, c1, r2, c2), kind+" "+model.Area(s.Name(), r1, c1, r2, c2))
		}
	}
	pivots, err := s.RelParts(pivotTableRel)
	if err != nil {
		return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " cannot be edited safely", Detail: "its relationships cannot be read: " + err.Error()}
	}
	for _, p := range pivots {
		loc, err := pivotLocation(env, p.Part)
		if err != nil {
			return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: "the pivot table " + p.Part + " on the sheet cannot be read", Detail: err.Error()}
		}
		if box.Meets(loc) {
			return refuse("overlaps a pivot table at "+model.Area(s.Name(), loc.R1, loc.C1, loc.R2, loc.C2), "pivot table "+model.Area(s.Name(), loc.R1, loc.C1, loc.R2, loc.C2))
		}
	}
	return nil
}

// pivotLocation reads a pivot table part's location@ref.
func pivotLocation(env *Env, part string) (sheet.Box, error) {
	doc, err := env.WS.SmallTree(part)
	if err != nil {
		return sheet.Box{}, err
	}
	root := doc.Root()
	if root == nil {
		return sheet.Box{}, errNoLocation
	}
	loc := root.Child(root.Space(), "location")
	if loc == nil {
		return sheet.Box{}, errNoLocation
	}
	v, _ := loc.Attr("ref")
	r, ok := formula.ParseArea(v)
	if !ok {
		return sheet.Box{}, errNoLocation
	}
	r1, c1, r2, c2 := r.Bounds()
	return sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}, nil
}

// headerNames reads the header row of a new table at box on s (one
// scan of the row, Sheet.Each) and returns its column names
// (CheckHeaders). A shared string that cannot be read is
// unreadable_target at at.
func headerNames(env *Env, s *edit.Sheet, box sheet.Box) ([]string, error) {
	cells := map[int]HeaderCell{}
	var sst *sheet.SST
	err := s.Each(box.R1, box.C1, box.R1, box.C2, func(c edit.Cell) error {
		h := HeaderCell{Col: c.Col}
		r := c.Raw
		switch {
		case r.F.Present:
			h.Kind = "a formula"
		case r.T == "s":
			if !r.HasV {
				h.Kind = "empty"
				break
			}
			i, err := strconv.Atoi(r.V)
			if err != nil || i < 0 {
				return &edit.Unreadable{Target: model.Cell(s.Name(), c.Row, c.Col), Detail: "invalid shared string index"}
			}
			if sst == nil {
				if sst, err = env.WS.SST(); err != nil {
					return err
				}
				if sst == nil {
					return &edit.Unreadable{Target: model.Cell(s.Name(), c.Row, c.Col), Detail: "shared strings are missing"}
				}
			}
			text, err := sst.Text(i)
			if err != nil {
				return &edit.Unreadable{Target: model.Cell(s.Name(), c.Row, c.Col), Detail: err.Error()}
			}
			h.Text, h.OK = text, true
		case r.T == "inlineStr":
			if !r.HasIS {
				h.Kind = "empty"
				break
			}
			h.Text, h.OK = sml.UnescapeX(r.IS), true
		case r.T == "str":
			h.Text, h.OK = sml.UnescapeX(r.V), r.HasV
			if !r.HasV {
				h.Kind = "empty"
			}
		case !r.HasV:
			h.Kind = "empty"
		case r.T == "b":
			h.Kind = "a boolean"
		case r.T == "e":
			h.Kind = "an error"
		case r.T == "d":
			h.Kind = "a date"
		default:
			h.Kind = "a number"
		}
		cells[c.Col] = h
		return nil
	})
	if err != nil {
		return nil, FromEdit(err, "at")
	}
	return CheckHeaders(s.Name(), box.R1, box.C1, box.C2, cells)
}
