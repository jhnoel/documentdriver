package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// TestTextReplaceCellLimit: a replacement may fill a cell to
// model.MaxText UTF-16 units and not past it.
func TestTextReplaceCellLimit(t *testing.T) {
	half := strings.Repeat("a", 100) + strings.Repeat("-", 67)
	b := book(`<row r="1"><c r="A1" t="inlineStr"><is><t>` + half + `</t></is></c></row>`)
	replace := func(with string) *run {
		return runOps(t, b, &ops.TextReplace{At: ops.AtText("Budget!A1"), Select: "a", With: with, All: true})
	}
	fits := strings.Repeat("\U0001F600", (model.MaxText-67)/200) + "b" // 100 times 327 units
	if got := replace(fits).ok().cells("Budget!A1")["A1"]; !strings.Contains(got, fits) {
		t.Error("the text at the limit is not written")
	}
	replace(fits+"b").refused(0, cli.CodeOperationFailed, "with")
	replace(strings.Repeat("b", 1<<24)).refused(0, cli.CodeOperationFailed, "with")
	r := runOps(t, b, &ops.TextReplace{At: ops.AtText("Budget!A1"), Select: "a", With: strings.Repeat("b", model.MaxText), Occurrence: ops.Ptr(uint32(3))})
	r.refused(0, cli.CodeOperationFailed, "with")
}

// TestTextReplaceRepeatedSharedString: a shared string that many cells
// show counts once per cell, and one cell or all of them can change.
func TestTextReplaceRepeatedSharedString(t *testing.T) {
	const n = 2000
	long := strings.Repeat("x", 30000) + "q"
	var rows strings.Builder
	for range n {
		rows.WriteString(`<row><c t="s"><v>1</v></c></row>`)
	}
	b := book(rows.String())
	b.SST = []string{"<t>q</t>", "<t>" + long + "</t>"}
	replace := func(o ops.TextReplace) *run {
		o.At, o.Select, o.With = ops.AtText("sheet:Budget"), "q", "z"
		return runOps(t, b, &o)
	}
	replace(ops.TextReplace{}).refused(0, cli.CodeAmbiguous, "select")
	r := replace(ops.TextReplace{Occurrence: ops.Ptr(uint32(n))}).ok()
	if c := r.env[0].Changed; len(c) != 1 || c[0].ID != "Budget!A2000" {
		t.Error(c)
	}
	if x := r.sheet(1); strings.Count(x, "xz</t>") != 1 {
		t.Error("the last cell alone does not hold the new text")
	}
}
