package shift

import (
	"errors"
	"fmt"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestTableRowCounts checks what a row delete may take from a table on
// A20:B24 by its header and totals row counts.
func TestTableRowCounts(t *testing.T) {
	for _, tc := range []struct {
		counts    string
		at, count int
		want      string
	}{
		{` totalsRowCount="1"`, 24, 1, ""},
		{` totalsRowCount="1"`, 21, 3, ""},
		{` totalsRowCount="1"`, 23, 1, "A20:B23"},
		{` totalsRowCount="0"`, 24, 1, "A20:B23"},
		{` headerRowCount="0"`, 20, 1, "A20:B23"},
		{` headerRowCount="0"`, 20, 5, ""},
		{` headerRowCount="0" totalsRowCount="1"`, 20, 4, ""},
		{``, 20, 1, ""},
		{``, 21, 4, ""},
		{``, 21, 3, "A20:B21"},
		{``, 10, 2, "A18:B22"},
		{` headerRowCount="999999999" totalsRowCount="999999999"`, 10, 2, "A18:B22"},
	} {
		xml := func(ref string) string { return fmt.Sprintf(`<table ref="%s"%s/>`, ref, tc.counts) }
		got, err := Table(xml("A20:B24"), formula.Edit{Sheet: "S", Kind: formula.DeleteRows, At: tc.at, Count: tc.count})
		var refused *Refused
		if tc.want == "" {
			if !errors.As(err, &refused) {
				t.Errorf("%s delete %d+%d: %q, %v; want a refusal", tc.counts, tc.at, tc.count, got, err)
			}
		} else if err != nil || got != xml(tc.want) {
			t.Errorf("%s delete %d+%d: %q, %v; want %s", tc.counts, tc.at, tc.count, got, err, tc.want)
		}
	}
}
