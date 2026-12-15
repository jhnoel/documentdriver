package apply

import (
	"slices"
	"strings"
	"testing"
	"unicode"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// The overwrite half of the result sweep (ruling C15): a ref-error
// hazard is reported only while the output still holds the #REF! the
// shift wrote.

// overwriteBase is the name of the sweep plan (a row delete alone)
// whose ref-error hazards overwritePlans builds on.
const overwriteBase = "row.delete"

// checkedPlan is a sweep plan with an extra check of its result (nil:
// resultMismatches alone). check returns its mismatches and may count
// what it saw in counts.
type checkedPlan struct {
	resultPlan
	check func(t *testing.T, res *Result, out []byte, counts map[string]int) []string
}

// checkedPlans wraps plans with no extra check.
func checkedPlans(plans []resultPlan) []checkedPlan {
	out := make([]checkedPlan, len(plans))
	for i, p := range plans {
		out[i] = checkedPlan{resultPlan: p}
	}
	return out
}

// overwritePlans returns, for base (the row delete) and its result res,
// the plans that add one op after it: on its first single-cell
// ref-error, cell.set of a value, cell.set of a formula the agent types
// a #REF! into, and range.clear, each of which must drop that hazard;
// cell.set of a cell elsewhere (XFA1), which must leave the hazards as
// base reported them; and on its first name ref-error, name.set, which
// must drop it.
func overwritePlans(base []ops.Spec, res *Result) []checkedPlan {
	var cell, name string
	var ids []string
	for _, h := range res.Hazards {
		if h.Kind != "ref-error" {
			continue
		}
		ids = append(ids, normalID(h.ID))
		ref, err := model.ParseRef(h.ID)
		switch {
		case err != nil:
		case ref.Kind == model.RefName && name == "":
			name = h.ID
		case ref.Kind == model.RefRange && ref.Range.Single && cell == "":
			cell = h.ID
		}
	}
	then := func(s ops.Spec) []ops.Spec { return append(slices.Clone(base), s) }
	var out []checkedPlan
	gone := func(label, id string, s ops.Spec) {
		out = append(out, checkedPlan{resultPlan{overwriteBase + ", " + label, then(s)}, droppedCheck(id)})
	}
	if cell != "" {
		gone("cell.set value", cell, &ops.CellSet{At: ops.AtCell(cell), Value: ops.Num(1)})
		gone("cell.set typed #REF!", cell, &ops.CellSet{At: ops.AtCell(cell), Value: ops.Fx("=#REF!+1")})
		gone("range.clear", cell, &ops.RangeClear{At: ops.AtRange(cell)})
	}
	if name != "" {
		gone("name.set", name, &ops.NameSet{At: ops.AtName(name), RefersTo: "=1"})
	}
	if len(ids) > 0 {
		sheet := base[0].(*ops.RowDelete).At.Sheet
		elsewhere := &ops.CellSet{At: ops.AtCell(model.Cell(sheet, 1, formula.MaxCols-2)), Value: ops.Num(1)}
		out = append(out, checkedPlan{resultPlan{overwriteBase + ", cell.set elsewhere", then(elsewhere)}, sameRefErrors(ids)})
	}
	return out
}

// droppedCheck returns the check that the ref-error id is not reported,
// unless its sheet's conditional formats or validations hold a #REF!
// in the output (the hazard is then kept: one there has the same kind
// of id and cannot be told apart; counted, not a mismatch).
func droppedCheck(id string) func(*testing.T, *Result, []byte, map[string]int) []string {
	return func(t *testing.T, res *Result, out []byte, counts map[string]int) []string {
		t.Helper()
		if !slices.ContainsFunc(res.Hazards, func(h plan.Hazard) bool { return h.Kind == "ref-error" && normalID(h.ID) == normalID(id) }) {
			counts["overwrite: hazard dropped"]++
			return nil
		}
		if sheetFormulasHoldRef(t, out, id) {
			counts["overwrite: hazard kept, the sheet's formats or validations hold #REF!"]++
			return nil
		}
		return []string{"ref-error reported on what the plan overwrote: " + id}
	}
}

// sameRefErrors returns the check that the ref-error ids are want
// (normalID spellings, in order).
func sameRefErrors(want []string) func(*testing.T, *Result, []byte, map[string]int) []string {
	return func(_ *testing.T, res *Result, _ []byte, counts map[string]int) []string {
		var got []string
		for _, h := range res.Hazards {
			if h.Kind == "ref-error" {
				got = append(got, normalID(h.ID))
			}
		}
		if !slices.Equal(got, want) {
			return []string{"ref-errors " + strings.Join(got, ",") + " after a cell set elsewhere, " + strings.Join(want, ",") + " before"}
		}
		counts["overwrite: untouched hazards kept"] += len(want)
		return nil
	}
}

// sheetFormulasHoldRef reports whether, in out, the conditional formats
// or data validations of the sheet of id hold a #REF!.
func sheetFormulasHoldRef(t *testing.T, out []byte, id string) bool {
	t.Helper()
	ref, err := model.ParseRef(id)
	if err != nil || ref.Sheet == "" {
		return false
	}
	c, err := read.Cells(out, read.CellsRequest{Sheet: model.SheetID(ref.Sheet), Limit: 1}, read.Options{})
	if err != nil {
		return false
	}
	b, err := cli.Marshal([]any{c.ConditionalFormats, c.Validations})
	if err != nil {
		t.Fatal(err)
	}
	return strings.Contains(string(b), "#REF!")
}

// swapCase returns s with the case of each letter swapped ("Data" is
// "dATA"), a name that differs from s in case only; s itself when it
// has no cased letter.
func swapCase(s string) string {
	out := []rune(s)
	for i, r := range out {
		switch {
		case unicode.IsUpper(r):
			out[i] = unicode.ToLower(r)
		case unicode.IsLower(r):
			out[i] = unicode.ToUpper(r)
		}
	}
	if casefold.Simple(string(out)) != casefold.Simple(s) {
		return s // a letter whose swap folds elsewhere
	}
	return string(out)
}
