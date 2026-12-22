package integrity

import (
	"fmt"
	"testing"
)

// TestIntroducedPastKeys: with more distinct findings of a kind in a part
// than keys are kept, fewer or as many introduce nothing, and one more
// does; so too in a copy of the part.
func TestIntroducedPastKeys(t *testing.T) {
	const kind, src, dup = WorksheetSST, "/xl/worksheets/sheet1.xml", "/xl/worksheets/sheet2.xml"
	findings := func(part string, from, to int) *Findings {
		f := &Findings{}
		for i := from; i < to; i++ {
			f.add(kind, part, fmt.Sprint(i), "")
		}
		return f
	}
	before := findings(src, 0, maxKeys+44)
	for _, tc := range []struct {
		from, to int
		want     bool
	}{{0, maxKeys + 44, false}, {1, maxKeys + 44, false}, {maxKeys + 40, maxKeys + 44, false}, {0, maxKeys + 45, true}} {
		if got := len(Introduced(before, findings(src, tc.from, tc.to))) > 0; got != tc.want {
			t.Errorf("%d to %d: introduced %v", tc.from, tc.to, got)
		}
		after := findings(dup, tc.from, tc.to)
		budget := copyBudget(before, after, map[string]string{dup: src})
		if got := len(Introduced(budget, after)) > 0; got != tc.want {
			t.Errorf("copy, %d to %d: introduced %v", tc.from, tc.to, got)
		}
	}
	// A key the input names is still compared by itself.
	after := findings(src, 1, maxKeys+44)
	after.add(kind, src, "5", "")
	if got := Introduced(before, after); len(got) != 1 || got[0].Key != "5" {
		t.Errorf("introduced %v, want the key 5", got)
	}
}
