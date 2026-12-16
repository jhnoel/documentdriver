package xlsxcli

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/xlsx/integrity"
)

// hazardsHelp is `xlsx help hazards`: the kinds an apply or create
// result's hazards take. The integrity check's kinds are generated from
// integrity.Kinds (ruling C13: one place lists them, never a
// hand-kept list in the contract); TestHelpHazards checks that every
// kind findings.go declares is there.
func hazardsHelp() string {
	var b strings.Builder
	b.WriteString(`Hazards in an apply or create result: {"kind", "id", "detail", "new"}.
new is true when the plan made the hazard, false when the input had it.

The tool's own kinds:
  stale-values  id "workbook": the save asks Excel to recalculate on open, so
                stored values of formula cells may be out of date until then.
  ref-error     id the cell or name: a delete turned a reference in its
                formula into #REF!.

The integrity check runs on the parts the plan changed. A fault the plan
would introduce refuses the plan (invalid_output); a fault the input
already had in a changed part is a hazard of the check's kind, id the
part. The check's kinds:
`)
	kinds := integrity.Kinds()
	width := 0
	for _, k := range kinds {
		width = max(width, len(k.Kind))
	}
	for _, k := range kinds {
		b.WriteString("  " + string(k.Kind) + strings.Repeat(" ", width-len(k.Kind)+2) + k.Doc + "\n")
	}
	return b.String()
}
