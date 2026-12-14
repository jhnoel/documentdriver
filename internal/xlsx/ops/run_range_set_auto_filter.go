package ops

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// RangeSetAutoFilter is range.set_auto_filter. Its fields are those of
// read's auto_filter.
type RangeSetAutoFilter struct {
	At      RangeAddress   `json:"at" doc:"The filter's range, its header row first: Budget!A1:D20 (as read shows it in auto_filter)."`
	Columns []FilterColumn `json:"columns" plan:"optional" doc:"The filter's criteria as read shows them: [{\"column\":\"B\",\"values\":[\"East\"]}]. Criteria are read-only: given, they must be what read shows for the sheet's filter at the same range; left out, the stored criteria are kept."`
}

// FilterColumn is one filtered column of an auto_filter, as read shows
// it.
type FilterColumn struct {
	Column string         `json:"column" doc:"The column's letter on the sheet: B."`
	Values []string       `json:"values" plan:"optional" doc:"The values shown, as stored."`
	Blank  *bool          `json:"blank" doc:"Blank cells are shown too."`
	Custom []CustomFilter `json:"custom" plan:"optional" doc:"One or two conditions: [{\"operator\":\"greater_than\",\"value\":\"100\"}]."`
	And    *bool          `json:"and" doc:"Both conditions must hold (else either)."`
}

// CustomFilter is one custom condition of a filtered column.
type CustomFilter struct {
	Operator string `json:"operator" doc:"equal, less_than, less_than_or_equal, not_equal, greater_than_or_equal or greater_than."`
	Value    string `json:"value" doc:"The value compared, as stored (* and ? are wildcards)."`
}

// opRangeSetAutoFilter is range.set_auto_filter's entry in the
// operation table.
var opRangeSetAutoFilter = OpDef{
	Name: "range.set_auto_filter", New: func() Spec { return &RangeSetAutoFilter{} },
	Summary: "Turns on a sheet's filter (the header-row buttons) over a range, or moves it there; a sheet has one. Criteria are not written: a new or moved filter shows every row.",
	Rules:   setAutoFilterRules,
	Refuses: []string{
		"criteria other than those read shows for the filter at the same range",
		"moving a filter that has criteria (they hide rows the tool cannot tell from rows hidden by hand)",
		"a range that overlaps a table (a table has a filter of its own)",
	},
}

// Run sets the sheet's autoFilter to at. A filter already at at is a
// no-op when columns is left out or shows as the stored criteria
// (sheet.ShowAutoFilter), and operation_failed at columns otherwise:
// nothing is written, the defined name included. Otherwise columns
// must be empty (operation_failed at columns), the current filter must
// have no criteria (AutoFilter.Criteria: operation_failed at at,
// detail the filter) and at must not meet a table (operation_failed,
// detail the table); the autoFilter is written at at (MovedAutoFilter:
// a moved one keeps its own attributes and drops its button settings
// and sort state), and the sheet's _xlnm._FilterDatabase name is set to
// it (edit.SetFilterDatabase). A filter that cannot be read is
// unreadable_target at at. Changed: at, and the name when it changed.
func (o *RangeSetAutoFilter) Run(env *Env) error {
	a := o.At
	s, err := env.Sheet(a.Sheet, "at")
	if err != nil {
		return err
	}
	box := sheet.Box{R1: a.R1, C1: a.C1, R2: a.R2, C2: a.C2}
	want := planFilterColumns(o.Columns)
	xml, cur, present, err := sheetAutoFilter(s)
	if err != nil {
		return err
	}
	if present && cur.RefOK && cur.Box == box {
		if o.Columns == nil {
			return nil
		}
		if shown, _ := sheet.ShowAutoFilter(cur); SameFilterColumns(shown, want) {
			return nil
		}
		return Refuse(cli.CodeOperationFailed, "columns", "filter criteria are read-only: columns must be what read shows for the filter at %s, or left out", model.Area(s.Name(), box.R1, box.C1, box.R2, box.C2))
	}
	if len(o.Columns) > 0 {
		return Refuse(cli.CodeOperationFailed, "columns", "filter criteria are read-only: a new or moved filter is written without them; leave columns out")
	}
	if present && cur.Criteria() {
		return filterCriteriaRefusal(s.Name(), cur, "moved")
	}
	tables, err := env.WS.Tables(s.Name())
	if err != nil {
		return FromEdit(err, "at")
	}
	for _, t := range tables {
		r1, c1, r2, c2 := t.Ref.Bounds()
		if box.Meets(sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2}) {
			return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "the range overlaps a table, which has a filter of its own", Detail: t.Name}
		}
	}
	out, err := MovedAutoFilter(xml, present, cur, s.Prefix(), box)
	if err != nil {
		return FromEdit(err, "at")
	}
	if err := s.SetElement("autoFilter", out); err != nil {
		return err
	}
	changed, err := env.WS.SetFilterDatabase(s.Name(), FilterDatabaseText(s.Name(), box))
	if err != nil {
		return FromEdit(err, "at")
	}
	env.ChangedRange(a.Sheet, a.R1, a.C1, a.R2, a.C2)
	if changed {
		env.ChangedName(model.NameID(s.Name(), edit.FilterDatabase))
	}
	return nil
}
