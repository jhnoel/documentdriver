package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// TestRangeFormatRowWithoutCustomFormat: a row's s counts only with
// customFormat; a row without it takes the new format over style 0.
func TestRangeFormatRowWithoutCustomFormat(t *testing.T) {
	yes := true
	format := func(row string) string {
		b := book(row)
		b.XFs = []int{0, 14}
		r := runOps(t, b, &ops.RangeFormat{At: ops.AtRange("Budget!1:1"), Bold: &yes}).ok()
		styles := r.part("/xl/styles.xml")
		xfs := styles[strings.Index(styles, "<cellXfs"):strings.Index(styles, "</cellXfs>")]
		return xfs[strings.LastIndex(xfs, "<xf"):]
	}
	if x := format(`<row r="1" s="1"/>`); !strings.Contains(x, `numFmtId="0"`) {
		t.Errorf("without customFormat: %s", x)
	}
	if x := format(`<row r="1" s="1" customFormat="1"/>`); !strings.Contains(x, `numFmtId="14"`) {
		t.Errorf("with customFormat: %s", x)
	}
}
