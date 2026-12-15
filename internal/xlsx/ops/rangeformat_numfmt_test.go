package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestRangeFormatNumberFormatRefused: a number_format the format-code
// grammar cannot lex is refused at the field, with the plan (hunt 6
// #5: these were written as numFmts).
func TestRangeFormatNumberFormatRefused(t *testing.T) {
	for _, code := range []string{"[Red", "[", `0"`, `"`, `0\`, "0_", "0*", "[$-409", "0;0;0;@;@"} {
		plan := `{"ops":[{"op":"range.format","at":"Budget!A1","number_format":` + quote(code) + `}]}`
		_, errs := ops.ParsePlan([]byte(plan))
		if len(errs) != 1 || errs[0].Code != "invalid_operation" || errs[0].Path != "ops[0].number_format" {
			t.Errorf("%q: %v, want one invalid_operation at ops[0].number_format", code, errs)
		}
	}
	for _, code := range []string{"0.00", `#,##0;[Red]-#,##0`, "[$-409]mmmm d, yyyy", `0" kg"`, "General"} {
		plan := `{"ops":[{"op":"range.format","at":"Budget!A1","number_format":` + quote(code) + `}]}`
		if _, errs := ops.ParsePlan([]byte(plan)); len(errs) != 0 {
			t.Errorf("%q: %v, want accepted", code, errs)
		}
	}
}

// quote is s as a JSON string (the codes here hold only " and \ to
// escape).
func quote(s string) string {
	return `"` + strings.NewReplacer(`\`, `\\`, `"`, `\"`).Replace(s) + `"`
}

// TestRangeFormatGeneralAnyCase: General in any case is the built-in
// format 0, never a custom numFmt (hunt 6 #5: "general" became 164).
func TestRangeFormatGeneralAnyCase(t *testing.T) {
	xlsxtest.Skip(t, func() {
		r := runOps(t, book(`<row r="1"><c r="A1" s="1"><v>1</v></c></row>`),
			&ops.RangeFormat{At: ops.AtRange("Budget!A1"), NumberFormat: ops.Ptr("general")}).ok()
		st := r.part("/xl/styles.xml")
		if strings.Contains(st, "<numFmt ") || !strings.Contains(st, `<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs>`) {
			t.Errorf("styles: %s", st)
		}
		if x := r.sheet(1); !strings.Contains(x, `<c r="A1" s="5">`) {
			t.Errorf("sheet: %s", x)
		}
	})
}
