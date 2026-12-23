package formula

import (
	"errors"
	"testing"
)

// TestDropSheet checks each DropSheet rule on a workbook whose tabs are
// Jan, Feb, Mar, Gone and My Sheet, with table Sales on Gone.
func TestDropSheet(t *testing.T) {
	order := []string{"Jan", "Feb", "Mar", "Gone", "My Sheet"}
	tables := []string{"Sales"}
	for _, c := range []struct {
		src, name, want string
		refErr, depends bool
	}{
		{"SUM(A1:B2)", "Gone", "SUM(A1:B2)", false, false},
		{"Gone!A1+1", "Gone", "#REF!+1", true, true},
		{"gone!$A$1:$B$2", "Gone", "#REF!", true, true},
		{"SUM('Gone'!A:A)", "Gone", "SUM(#REF!)", true, true},
		{"Gone!#REF!", "Gone", "#REF!", true, true},
		{"Gone!Rate*2", "Gone", "#REF!*2", true, true},
		{"OFFSET(Gone!A1,,,Gone!B1)", "Gone", "OFFSET(#REF!,,,#REF!)", true, true},
		{"Feb!A1+Gone!A1", "Gone", "Feb!A1+#REF!", true, true},
		{"[1]Gone!A1", "Gone", "[1]Gone!A1", false, false},
		{`INDIRECT("Gone!A1")`, "Gone", `INDIRECT("Gone!A1")`, false, false},
		{"GoneX!A1", "Gone", "GoneX!A1", false, false},
		{"SUM(Sales[Qty])", "Gone", "SUM(#REF!)", true, true},
		{"ROWS(sales[#All])+Sales", "Gone", "ROWS(#REF!)+#REF!", true, true},
		{"Other[Qty]", "Gone", "Other[Qty]", false, false},
		// 3-D spans.
		{"SUM(Jan:Mar!A1)", "Jan", "SUM(Feb:Mar!A1)", false, true},
		{"SUM(Jan:Mar!A1)", "Mar", "SUM(Jan:Feb!A1)", false, true},
		{"SUM(Jan:Mar!A1)", "Feb", "SUM(Jan:Mar!A1)", false, true},
		{"SUM(Mar:Jan!A1)", "Mar", "SUM(Feb:Jan!A1)", false, true},
		{"SUM(Jan:Feb!A1)", "Jan", "SUM(Feb!A1)", false, true},
		{"SUM(Gone:Gone!A1)", "Gone", "SUM(#REF!)", true, true},
		{"SUM(Mar:'My Sheet'!A1)", "Mar", "SUM('Gone:My Sheet'!A1)", false, true},
		{"SUM(Jan:Feb!A1)", "Gone", "SUM(Jan:Feb!A1)", false, false},
		// A narrowed span whose first end would join the token before it
		// (A:Mar reads as the columns A:MAR) is written quoted apart.
		{"A:Gone:Jan!A1", "Gone", "A:'Mar':'Jan'!A1", false, true},
		{"x1:Gone:Jan!A1", "Gone", "x1:Mar:Jan!A1", false, true},
	} {
		d, err := DropSheet(c.src, Tabs{Order: order}, c.name, tables)
		if err != nil {
			t.Errorf("DropSheet(%q, %s): %v", c.src, c.name, err)
			continue
		}
		if d.Text != c.want || d.RefError != c.refErr || d.Depends != c.depends {
			t.Errorf("DropSheet(%q, %s) = %q ref %v depends %v, want %q ref %v depends %v",
				c.src, c.name, d.Text, d.RefError, d.Depends, c.want, c.refErr, c.depends)
		}
		if err := Validate(d.Text); err != nil {
			t.Errorf("DropSheet(%q) = %q does not validate: %v", c.src, d.Text, err)
		}
	}
}

// TestDropSheetRefuses checks the refusals: a function qualified by the
// deleted sheet, a span end that is not a sheet of the workbook, and an
// intersection whose operand would become a bare #REF!, and a span
// after the range operator that narrows to one sheet and would join the
// name before it into a new span (Jan:Gone:Feb!A1 would be Jan:Feb!A1,
// the span Jan:Feb, not Jan range Feb!A1) (FuzzDropSheet).
func TestDropSheetRefuses(t *testing.T) {
	order := []string{"Jan", "Feb", "Gone"}
	for _, src := range []string{"Gone!MyMacro(1)", "SUM(Gone:Nowhere!A1)", "A1 Gone!B1:C2", "Jan:Gone:Feb!A1", "SUM(Jan:'Gone':Feb!A)"} {
		_, err := DropSheet(src, Tabs{Order: order}, "Gone", nil)
		var r *Refusal
		if !errors.As(err, &r) {
			t.Errorf("DropSheet(%q) error = %v, want a *Refusal", src, err)
		}
	}
}

// TestDropSheetNoCells: a span narrows past sheets without cells, and is
// #REF! when only those are left in it.
func TestDropSheetNoCells(t *testing.T) {
	tabs := Tabs{Order: []string{"Jan", "Plot", "Feb", "Chart"}, NoCells: []bool{false, true, false, true}}
	for _, c := range []struct {
		src, name, want string
		ref             bool
	}{
		{"SUM(Jan:Feb!A1)", "Jan", "SUM(Feb!A1)", false},
		{"SUM(Feb:Jan!A1)", "Jan", "SUM(Feb!A1)", false},
		{"SUM(Jan:Feb!A1)", "Feb", "SUM(Jan!A1)", false},
		{"SUM(Jan:Plot!A1)", "Jan", "SUM(#REF!)", true},
		{"SUM(Jan:Chart!A1)", "Jan", "SUM(Feb:Chart!A1)", false},
		{"SUM(Plot:Chart!A1)", "Feb", "SUM(#REF!)", true},
		{"SUM(Chart:Plot!A1)", "Feb", "SUM(#REF!)", true},
		{"SUM(Jan:Chart!A1)", "Feb", "SUM(Jan:Chart!A1)", false},
		{"SUM(Jan:Chart!A1)", "Chart", "SUM(Jan:Feb!A1)", false},
	} {
		d, err := DropSheet(c.src, tabs, c.name, nil)
		if err != nil || d.Text != c.want || d.RefError != c.ref || !d.Depends {
			t.Errorf("DropSheet(%q, %s) = %+v, %v, want %q", c.src, c.name, d, err, c.want)
		}
	}
	if _, err := DropSheet("Jan:Plot!f(1)", tabs, "Jan", nil); err == nil {
		t.Error("a function with no sheet left is not refused")
	}
}
