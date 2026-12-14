package shift

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestElementAutoFilter: a structural edit keeps a sheet's filter
// pointing at its columns: filterColumn@colId (an offset from the
// filter's first column) follows its column on column edits, a deleted
// column's criteria go, and the filter's sortState and a worksheet
// sortState shift with the cells they name.
func TestElementAutoFilter(t *testing.T) {
	insB := formula.Edit{Sheet: "Budget", Kind: formula.InsertCols, At: 2, Count: 1}
	insA := formula.Edit{Sheet: "Budget", Kind: formula.InsertCols, At: 1, Count: 2}
	delB := formula.Edit{Sheet: "Budget", Kind: formula.DeleteCols, At: 2, Count: 1}
	insR := formula.Edit{Sheet: "Budget", Kind: formula.InsertRows, At: 5, Count: 2}
	delR := formula.Edit{Sheet: "Budget", Kind: formula.DeleteRows, At: 3, Count: 1}
	cols := `<autoFilter ref="A1:C9"><filterColumn colId="0"><filters><filter val="a"/></filters></filterColumn><filterColumn colId="1"><filters><filter val="b"/></filters></filterColumn><filterColumn colId="2"><customFilters><customFilter operator="greaterThan" val="3"/></customFilters></filterColumn></autoFilter>`
	sorted := `<autoFilter ref="A1:C9"><sortState ref="A2:C9"><sortCondition ref="B2:B9"/><sortCondition ref="C2:C9"/></sortState></autoFilter>`
	for _, tc := range []struct {
		name, local, in, want string
		e                     formula.Edit
	}{
		{"insert inside", "autoFilter", cols, `<autoFilter ref="A1:D9"><filterColumn colId="0"><filters><filter val="a"/></filters></filterColumn><filterColumn colId="2"><filters><filter val="b"/></filters></filterColumn><filterColumn colId="3"><customFilters><customFilter operator="greaterThan" val="3"/></customFilters></filterColumn></autoFilter>`, insB},
		{"insert before", "autoFilter", cols, `<autoFilter ref="C1:E9"><filterColumn colId="0"><filters><filter val="a"/></filters></filterColumn><filterColumn colId="1"><filters><filter val="b"/></filters></filterColumn><filterColumn colId="2"><customFilters><customFilter operator="greaterThan" val="3"/></customFilters></filterColumn></autoFilter>`, insA},
		{"delete a filtered column", "autoFilter", cols, `<autoFilter ref="A1:B9"><filterColumn colId="0"><filters><filter val="a"/></filters></filterColumn><filterColumn colId="1"><customFilters><customFilter operator="greaterThan" val="3"/></customFilters></filterColumn></autoFilter>`, delB},
		{"rows keep columns", "autoFilter", cols, `<autoFilter ref="A1:C11"><filterColumn colId="0"><filters><filter val="a"/></filters></filterColumn><filterColumn colId="1"><filters><filter val="b"/></filters></filterColumn><filterColumn colId="2"><customFilters><customFilter operator="greaterThan" val="3"/></customFilters></filterColumn></autoFilter>`, insR},
		{"filter sort grows", "autoFilter", sorted, `<autoFilter ref="A1:C11"><sortState ref="A2:C11"><sortCondition ref="B2:B11"/><sortCondition ref="C2:C11"/></sortState></autoFilter>`, insR},
		{"filter sort column deleted", "autoFilter", sorted, `<autoFilter ref="A1:B9"><sortState ref="A2:B9"><sortCondition ref="B2:B9"/></sortState></autoFilter>`, delB},
		{"filter sort row deleted", "autoFilter", sorted, `<autoFilter ref="A1:C8"><sortState ref="A2:C8"><sortCondition ref="B2:B8"/><sortCondition ref="C2:C8"/></sortState></autoFilter>`, delR},
		{"sheet sort", "sortState", `<sortState ref="A2:C9"><sortCondition ref="B2:B9"/></sortState>`, `<sortState ref="A2:D9"><sortCondition ref="C2:C9"/></sortState>`, insB},
		{"sheet sort gone", "sortState", `<sortState ref="B2:B9"><sortCondition ref="B2:B9"/></sortState>`, ``, delB},
		{"stale ref kept", "autoFilter", `<autoFilter ref="#REF!"><filterColumn colId="1"/></autoFilter>`, `<autoFilter ref="#REF!"><filterColumn colId="1"/></autoFilter>`, delB},
	} {
		t.Run(tc.name, func(t *testing.T) {
			got, _, err := Element(tc.local, tc.in, own, tc.e)
			if err != nil || got != tc.want {
				t.Errorf("Element(%s):\n got  %s %v\n want %s", tc.local, got, err, tc.want)
			}
		})
	}
}

// TestElementAutoFilterRefused: an x14 extension list inside the filter
// is not rewritten, so a column edit that reaches the filter's columns
// is refused; a row edit, and a column edit right of it, are not.
func TestElementAutoFilterRefused(t *testing.T) {
	x := `<autoFilter ref="A1:C9"><extLst><ext uri="{x}"/></extLst></autoFilter>`
	var r *Refused
	if _, _, err := Element("autoFilter", x, own, formula.Edit{Sheet: "Budget", Kind: formula.InsertCols, At: 2, Count: 1}); !errors.As(err, &r) {
		t.Errorf("column insert inside an x14 filter: %v, want Refused", err)
	}
	for _, e := range []formula.Edit{{Sheet: "Budget", Kind: formula.InsertRows, At: 2, Count: 1}, {Sheet: "Budget", Kind: formula.InsertCols, At: 4, Count: 1}} {
		if _, _, err := Element("autoFilter", x, own, e); err != nil {
			t.Errorf("%v: %v", e, err)
		}
	}
}
