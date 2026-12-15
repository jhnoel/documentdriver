package apply

import (
	"strings"
	"testing"
)

// TestCopyCarriesInputDefect is the docx row of ruling C17: a copy
// carries what its source holds, defects of the input included. Row 1
// of the table has a w:cantSplit whose w:val is not an ST_OnOff (a
// schema finding in the input); row.insert after it copies its row
// properties into the new row, defect included, and applies, the
// finding reported as a hazard with new false.
func TestCopyCarriesInputDefect(t *testing.T) {
	body := strings.Replace(gridBody, `<w:cantSplit/>`, `<w:cantSplit w:val="maybe"/>`, 1)
	if body == gridBody {
		t.Fatal("the fixture lacks row 1's w:cantSplit")
	}
	path := writeDocx(t, body)
	r := commit(t, path, opsText(t, path, "direct", `[{"op":"row.insert","at":"table:1/row:1","position":"after","count":1}]`))
	if r.Outcome != Committed {
		t.Fatalf("row.insert after a row with the input's own defect: %s %+v", r.Outcome, r.Diagnostic)
	}
	if n := strings.Count(tableXML(t, path), `<w:cantSplit w:val="maybe"/>`); n != 2 {
		t.Errorf("the defect is in %d rows, want the source's and the copy's:\n%s", n, tableXML(t, path))
	}
	var found bool
	for _, h := range r.Hazards {
		if strings.Contains(h.Detail, "cantSplit") {
			found = true
			if h.New {
				t.Errorf("hazard %+v: want new false", h)
			}
		}
	}
	if !found {
		t.Errorf("hazards %+v: want the copied w:cantSplit finding", r.Hazards)
	}
}
