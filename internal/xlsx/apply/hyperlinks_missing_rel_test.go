package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestHyperlinksDeleteMissingRel: deleting links, one of them with a
// relationship the sheet does not have, takes the relationships of the
// others.
func TestHyperlinksDeleteMissingRel(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := hlBook()
		b.Sheets[0].Tail = strings.Replace(b.Sheets[0].Tail, `"rIdL1"`, `"rIdGone"`, 1)
		_, _, after, err := tbRun(t, b, &ops.RangeDeleteHyperlink{At: ops.AtRange("Budget!A1:A5")})
		if err != nil {
			t.Fatal(err)
		}
		if rels := partOf(t, after, hlRels); strings.Contains(rels, `"rIdL2"`) || !strings.Contains(rels, `"rIdL3"`) {
			t.Errorf("relationships:\n%s", rels)
		}
	})
}
