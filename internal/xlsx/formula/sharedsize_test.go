package formula

import (
	"math"
	"math/rand/v2"
	"strings"
	"testing"
)

// written is how many bytes of text d holds: each part's once, and each
// plain formula.
func written(d Decision) int64 {
	n := 0
	if d.Kind != Keep {
		for _, p := range d.Parts {
			n += len(p.Text)
		}
	}
	for _, c := range d.Children {
		n += len(c.Text)
	}
	return int64(n)
}

// TestSharedSize: SharedSize is the length of what DecideShared writes,
// on the edited sheet and on another, and stops over the room it is given.
func TestSharedSize(t *testing.T) {
	for _, c := range []struct {
		own, text string
		e         Edit
		want      int64
	}{
		{"S", "A1+1", Edit{"S", InsertRows, 3, 1}, 0},
		{"S", "A3", Edit{"S", InsertRows, 5, 1}, 6 * 2},
		{"S", "A$2+A3", Edit{"S", InsertRows, 5, 1}, 6 * 6},
		{"O", "S!A3", Edit{"S", InsertRows, 5, 1}, 4 + 4},
		{"O", "S!A3&s!b9", Edit{"S", DeleteRows, 9, 1}, 12 + 9},
		{"O", "Q!A3", Edit{"S", InsertRows, 5, 1}, 0},
	} {
		g := Group{Ref: mustRange(t, "B1:B6"), Master: Cell{Row: 1, Col: 2}, Text: c.text}
		d, err := DecideShared(g, Sheets{Own: c.own, Order: []string{"S", "O", "Q"}}, c.e)
		if err != nil {
			t.Fatal(err)
		}
		if got := SharedSize(g, Sheets{Own: c.own}, c.e, math.MaxInt64); got != c.want || c.want > 0 && got != written(d) {
			t.Errorf("%s on %s, %+v: size %d, want %d, written %d", c.text, c.own, c.e, got, c.want, written(d))
		}
	}
}

// mustRange is ParseRange of a range the test spells.
func mustRange(t *testing.T, s string) Range {
	t.Helper()
	r, ok := ParseRange(s)
	if !ok {
		t.Fatalf("range %s", s)
	}
	return r
}

// TestSharedSizeRandom compares SharedSize with DecideShared on random
// groups: never more than what is written, and all of it but for a group
// split in two on its own sheet, whose two texts are left out;
// and what alike.write writes with Shift and Translate.
func TestSharedSizeRandom(t *testing.T) {
	r := rand.New(rand.NewPCG(7, 1)) //nolint:gosec // G404: test inputs
	refs := []string{"A1", "$A4", "A$5", "$A$6", "B2:C4", "B$2:C9", "A:C", "$2:5", "a7", "S!A5", "'S'!$B3:C$7", "O!C3",
		"[1]S!A4", "#REF!", "S!#REF!", "Z10", "S:O!A3", "A1048570", "XFA2", "C5:B2", "SUM(S!A1:A9)", "\"A1\"", "x_1",
		"A5:INDEX(A:A,3)", "x_1:B7", "(A5,b6)", "A5:B6 B5:C9", "-S!A6%", "IF(a5>S!C6,\"é\",B$7)", "{1,2}*Z9", "S!A9^2", "T[#All]", "A5+)", "B6&\"y", "$XFC1048000"}
	exact, total, wrote := 0, 0, 0
	for range 20000 {
		n := 1 + r.IntN(4)
		parts := make([]string, n)
		for i := range parts {
			parts[i] = refs[r.IntN(len(refs))]
		}
		var members []Cell
		for row := range 9 {
			for col := range 2 {
				if r.IntN(4) > 0 {
					members = append(members, Cell{Row: 4 + row, Col: 5 + col})
				}
			}
		}
		if len(members) == 0 {
			continue
		}
		g := Group{Ref: mustRange(t, "E4:F12"), Master: members[0], Text: strings.Join(parts, "+"), Members: members}
		sh := Sheets{Own: []string{"S", "O"}[r.IntN(2)], Order: []string{"S", "O"}}
		e := Edit{Sheet: "S", Kind: EditKind(r.IntN(4)), At: 1 + r.IntN(12), Count: 1 + r.IntN(3)} //nolint:gosec // G115: 0 to 3
		a := newAlike(g, sh, e, sh.Own == e.Sheet)
		for _, c := range members {
			got, gained, ok := a.write(g.Text, c)
			if !ok {
				continue
			}
			wrote++
			old, err := Translate(g.Text, g.Master, c)
			if err != nil {
				t.Fatalf("%q for %s: wrote %q, %v", g.Text, c, got, err)
			}
			want, err := Shift(old, sh, e)
			if err != nil || got != want || gained != (strings.Count(want, "#REF!") > strings.Count(old, "#REF!")) {
				t.Fatalf("%q for %s on %s, %+v: wrote %q, %v; want %q, %v", g.Text, c, sh.Own, e, got, gained, want, err)
			}
		}
		sum, refused := 0, false
		for _, c := range members {
			s, err := Translate(g.Text, g.Master, c)
			sum, refused = sum+len(s), refused || err != nil
		}
		if refused {
			sum = 0
		}
		if got := TranslatedSize(g.Text, g.Master, members, math.MaxInt64); got != int64(sum) {
			t.Fatalf("%q from %s to %v: size %d, want %d", g.Text, g.Master, members, got, sum)
		}
		size := SharedSize(g, sh, e, math.MaxInt64)
		d, err := DecideShared(g, sh, e)
		if err != nil {
			continue
		}
		want := written(d)
		if size > want {
			t.Fatalf("%q on %s, members %v, %+v: size %d, written %d (%+v)", g.Text, sh.Own, members, e, size, want, d)
		}
		if Validate(g.Text) == nil {
			total++
			if size == want {
				exact++
			}
		} else if size != 0 {
			t.Fatalf("%q, which does not lex: size %d", g.Text, size)
		}
		if room := want / 2; size > room {
			if got := SharedSize(g, sh, e, room); got <= room {
				t.Fatalf("%q: size %d with room %d, %d without", g.Text, got, room, size)
			}
		}
	}
	t.Logf("%d of %d exact, %d texts written", exact, total, wrote)
	if wrote < 20000 {
		t.Errorf("only %d texts written", wrote)
	}
	if exact < total*9/10 {
		t.Errorf("only %d of %d exact", exact, total)
	}
}
