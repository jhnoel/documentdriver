package formula

import (
	"math/rand"
	"reflect"
	"strings"
	"testing"
)

// TestAlikeIsConsistent: where the positions decide, comparing every
// member's formula gives the same answer.
func TestAlikeIsConsistent(t *testing.T) {
	r := rand.New(rand.NewSource(1)) //nolint:gosec // G404: a fixed seed for a test
	refs := []string{"A6", "$A$6", "A$7", "$B9", "A5:B8", "$A$5:A6", "A$8:B9", "A6:$A$12", "6:9", "$7:9", "A:C", "$B:D",
		"S!A6", "S!$A$6", "S!A5:A9", "T!A6", "T!$A6", "[1]S!A6", "A:A", "S:T!A2", "#REF!A6", "Tbl[x]", "S!A$6:A8", "a6"}
	seen := map[likeness]int{}
	for range 60000 {
		var parts []string
		for range 1 + r.Intn(3) {
			parts = append(parts, refs[r.Intn(len(refs))])
		}
		own := []string{"S", "T"}[r.Intn(2)]
		e := Edit{Sheet: "S", Kind: EditKind(r.Intn(4)), At: 1 + r.Intn(14), Count: 1 + r.Intn(3)} //nolint:gosec // G115: 0 to 3
		g := Group{Master: Cell{Row: 1 + r.Intn(9), Col: 1 + r.Intn(5)}, Text: strings.Join(parts, "+")}
		h, w := r.Intn(8), r.Intn(3)
		for row := g.Master.Row; row <= g.Master.Row+h; row++ {
			for col := g.Master.Col; col <= g.Master.Col+w; col++ {
				g.Members = append(g.Members, Cell{Row: row, Col: col})
			}
		}
		sh := Sheets{Own: own, Order: []string{"S", "T"}}
		onSheet := own == "S"
		moved := func(c Cell) (Cell, bool) {
			if !onSheet {
				return c, true
			}
			n, gone, err := shiftRange(Range{Kind: Cells, From: c, To: c, Single: true}, e)
			return n.From, !gone && err == nil
		}
		m2, ok := moved(g.Master)
		t2, err := Shift(g.Text, sh, e)
		if !ok || err != nil {
			continue
		}
		checkDecision(t, g, sh, e, moved)
		got := newAlike(g, sh, e, onSheet).members(g.Members, moved)
		seen[got]++
		if got == unsure {
			continue
		}
		gained := map[bool]bool{}
		part, ok, err := consistent(g.Members, m2, t2, moved, func(c Cell) (string, error) {
			old, err := Translate(g.Text, g.Master, c)
			if err != nil {
				return "", err
			}
			n, err := Shift(old, sh, e)
			gained[strings.Count(n, "#REF!") > strings.Count(old, "#REF!")] = true
			return n, err
		})
		if got == same && (err != nil || !ok || len(gained) != 1) || got == differ && ok {
			t.Fatalf("%q on %s from %v, %v: decided %d, compared %v, %v, %v", g.Text, own, g.Members, e, got, ok, err, gained)
		}
		if ok {
			d, err := DecideShared(g, sh, e)
			if err != nil || d.Kind != Keep || !reflect.DeepEqual(d.Parts[0].Members, part.Members) || d.Parts[0].RefError != gained[true] {
				t.Fatalf("%q on %s, %v: %+v, %v", g.Text, own, e, d, err)
			}
		}
	}
	if seen[same] < 1000 || seen[differ] < 1000 || seen[unsure] < 1000 {
		t.Errorf("decisions: %v", seen)
	}
}

// checkDecision checks that every member left reads, after the decision,
// what it read before.
func checkDecision(t *testing.T, g Group, sh Sheets, e Edit, moved func(Cell) (Cell, bool)) {
	t.Helper()
	type reads struct {
		text   string
		gained bool
	}
	want, got := map[Cell]reads{}, map[Cell]reads{}
	var refused error
	for _, c := range g.Members {
		c2, ok := moved(c)
		if !ok {
			continue
		}
		old, err := Translate(g.Text, g.Master, c)
		if err != nil {
			refused = err
			continue
		}
		n, err := Shift(old, sh, e)
		if err != nil {
			refused = err
			continue
		}
		want[c2] = reads{n, strings.Count(n, "#REF!") > strings.Count(old, "#REF!")}
	}
	d, err := DecideShared(g, sh, e)
	if (err != nil) != (refused != nil) {
		t.Fatalf("%q, %v: refused %v, want %v", g.Text, e, err, refused)
	}
	if err != nil {
		return
	}
	for _, p := range d.Parts {
		for _, c := range p.Members {
			n, err := Translate(p.Text, p.Master, c)
			if err != nil || !p.Ref.Contains(c.Row, c.Col) && d.Kind != Keep {
				t.Fatalf("%q, %v: part %+v, %v", g.Text, e, p, err)
			}
			gained := want[c].gained
			if p.Same {
				gained = p.RefError
			}
			got[c] = reads{n, gained}
		}
	}
	for _, c := range d.Children {
		got[c.Cell] = reads{c.Text, c.RefError}
	}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("%q on %s from %v, %v:\n%v\nwant\n%v", g.Text, sh.Own, g.Members, e, got, want)
	}
}
