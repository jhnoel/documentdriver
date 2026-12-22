package formula

import (
	"errors"
	"strings"
	"testing"
)

// TestSharedGroupSize: a group may hold 50,000,000 characters over its
// members, one of a short text more, and DecideShared refuses a
// longer one.
func TestSharedGroupSize(t *testing.T) {
	g := Group{Master: Cell{Row: 1, Col: 2}, Text: strings.Repeat("é", 5000)}
	if err := checkGroupSize(g, 10_000); err != nil {
		t.Errorf("at the bound: %v", err)
	}
	const want = "the shared formula at B1 has 5000 characters in each of 10001 cells, more than 50,000,000 in all"
	var r *Refusal
	if err := checkGroupSize(g, 10_001); !errors.As(err, &r) || r.Reason != want {
		t.Errorf("past the bound: %v", err)
	}
	short := Group{Master: g.Master, Text: strings.Repeat("1", 255)}
	if err := checkGroupSize(short, 1<<20); err != nil {
		t.Errorf("a short formula: %v", err)
	}
	g.Ref = Range{Kind: Cells, From: g.Master, To: Cell{Row: 10_001, Col: 2}}
	if _, err := DecideShared(g, Sheets{Own: "S"}, Edit{Sheet: "S", Kind: InsertRows, At: 1, Count: 1}); !errors.As(err, &r) || r.Reason != want {
		t.Errorf("DecideShared: %v", err)
	}
}
