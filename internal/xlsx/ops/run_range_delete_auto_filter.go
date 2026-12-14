package ops

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// RangeDeleteAutoFilter is range.delete_auto_filter.
type RangeDeleteAutoFilter struct {
	At TextScope `json:"at" doc:"The sheet whose filter goes, sheet:Budget, or a range that holds the filter's: Budget!A1:D20."`
}

// opRangeDeleteAutoFilter is range.delete_auto_filter's entry in the
// operation table.
var opRangeDeleteAutoFilter = OpDef{
	Name: "range.delete_auto_filter", New: func() Spec { return &RangeDeleteAutoFilter{} },
	Summary: "Turns off a sheet's filter. Cell values, formats and hidden rows are not changed; a sheet or range without a filter is left as it is.",
	Rules:   deleteAutoFilterRules,
	Refuses: []string{
		"a range that cuts the filter (holds some of its cells but not all)",
		"a filter that has criteria (they hide rows the tool cannot tell from rows hidden by hand)",
	},
}

// Run removes the sheet's autoFilter when its range lies inside at (a
// sheet address holds any, its range parsing or not); a filter that
// meets at but is not inside it is operation_failed at at (detail the
// filter's range), and one outside at, or none, is a no-op. A filter
// with criteria is operation_failed (filterCriteriaRefusal). The
// _xlnm._FilterDatabase name is kept, as Excel keeps it. Changed: the
// filter's range (the sheet's when it does not parse).
func (o *RangeDeleteAutoFilter) Run(env *Env) error {
	a := o.At
	s, err := env.Sheet(a.Sheet, "at")
	if err != nil {
		return err
	}
	_, cur, present, err := sheetAutoFilter(s)
	if err != nil || !present {
		return err
	}
	at := sheet.Box{R1: a.R1, C1: a.C1, R2: a.R2, C2: a.C2}
	switch {
	case a.Whole:
	case !cur.RefOK || !cur.Box.Meets(at):
		return nil
	case !cur.Box.Inside(at):
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "the range cuts the sheet's filter: give a range that holds all of it, or the sheet", Detail: filterAt(s.Name(), cur)}
	}
	if cur.Criteria() {
		return filterCriteriaRefusal(s.Name(), cur, "removed")
	}
	if err := s.SetElement("autoFilter", ""); err != nil {
		return err
	}
	if cur.RefOK {
		env.ChangedRange(a.Sheet, cur.Box.R1, cur.Box.C1, cur.Box.R2, cur.Box.C2)
	} else {
		env.ChangedSheet(s.Name(), 0)
	}
	return nil
}
