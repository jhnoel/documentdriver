package ops

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/html"
)

// TestRunUnitsSoftHyphen: a w:softHyphen is the character U+00AD in the
// comparison of paragraph.replace, as read shows it once it shows soft
// hyphens (wt/docx-ruby-shy), so read's markup sent back matches it.
func TestRunUnitsSoftHyphen(t *testing.T) {
	p := hiddenPara(t, `<w:r><w:t>co</w:t><w:softHyphen/><w:t>op</w:t><w:noBreakHyphen/></w:r>`)
	var got []unit
	if !runUnits(p.FirstElement(), unitCtx{top: p.FirstElement()}, nil, &got) {
		t.Fatal("runUnits does not follow the run")
	}
	want := []rune{'c', 'o', '­', 'o', 'p', '‑'}
	if len(got) != len(want) {
		t.Fatalf("got %d units, want %d", len(got), len(want))
	}
	for i, u := range got {
		if u.kind != html.AtomChar || u.r != want[i] {
			t.Errorf("unit %d: kind %d rune %U, want a character %U", i, u.kind, u.r, want[i])
		}
	}
}
