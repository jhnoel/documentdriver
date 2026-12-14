package ops

import "testing"

func TestSetColumnsChunk(t *testing.T) {
	h := false
	s := 0
	src := `<x:cols><x:col min='1' max='4' hidden="1" style="3" extra="a&gt;b"/></x:cols>`
	got, err := SetColumns(src, "x:", 2, 3, nil, &h, &s)
	// Q2 byte rule (EditTag): a changed attribute keeps its quote and
	// spacing; only its value bytes change.
	want := `<x:cols><x:col min='1' max='1' hidden="1" style="3" extra="a&gt;b"/><x:col min='2' max='3' extra="a&gt;b"/><x:col min='4' max='4' hidden="1" style="3" extra="a&gt;b"/></x:cols>`
	if err != nil || got != want {
		t.Fatalf("got %s, %v; want %s", got, err, want)
	}
	for _, bad := range []string{`<cols><col min="x" max="2"/></cols>`, `<cols><col min="2" max="3"/><col min="3" max="4"/></cols>`} {
		if _, err := SetColumns(bad, "", 1, 2, nil, nil, nil); err == nil {
			t.Errorf("accepted %s", bad)
		}
	}
}

// TestSetColumnsChunkBytes pins the EditTag byte rules the cols kernel
// keeps (Q2): a changed attribute keeps its spacing and quote, and a
// new attribute is inserted right after the last attribute's closing
// quote, with whitespace before "/>" staying after it.
func TestSetColumnsChunkBytes(t *testing.T) {
	w20 := 20.0
	got, err := SetColumns(`<cols><col  min='1'   max = "3"  width='9'/></cols>`, "", 2, 2, &w20, nil, nil)
	want := `<cols><col  min='1'   max = "1"  width='9'/><col  min='2'   max = "2"  width='20' customWidth="1"/><col  min='3'   max = "3"  width='9'/></cols>`
	if err != nil || got != want {
		t.Fatalf("spacing kept: got %s, %v; want %s", got, err, want)
	}
	got, err = SetColumns(`<cols><col min="1" max="4"  /></cols>`, "", 2, 2, &w20, nil, nil)
	want = `<cols><col min="1" max="1"  /><col min="2" max="2" width="20" customWidth="1"  /><col min="3" max="4"  /></cols>`
	if err != nil || got != want {
		t.Fatalf("insertion point: got %s, %v; want %s", got, err, want)
	}
}

// TestSetColumnsHeld: values a run or a column already has change
// nothing: the run is not split, no empty col is added, and cols comes
// back as it was ("" stays ""); a value that differs still splits.
func TestSetColumnsHeld(t *testing.T) {
	run := `<cols><col min="1" max="5" width="12.50" customWidth="true" style="3"/></cols>`
	w, w2, w9, s0, s3, s4, shown, hide := 12.5, 13.0, 9.0, 0, 3, 4, false, true
	for _, c := range []struct {
		name, cols string
		from, to   int
		w          *float64
		h          *bool
		s          *int
		want       string
	}{
		{"same width inside", run, 2, 2, &w, nil, nil, run},
		{"same style inside", run, 2, 4, nil, nil, &s3, run},
		{"shown inside", run, 1, 5, nil, &shown, nil, run},
		{"all held", run, 3, 3, &w, &shown, &s3, run},
		{"shown and style 0 past the run", run, 6, 9, nil, &shown, &s0, run},
		{"shown across the end", run, 4, 8, nil, &shown, nil, run},
		{"no cols", "", 2, 2, nil, &shown, &s0, ""},
		{"empty cols", "<cols/>", 2, 2, nil, &shown, nil, "<cols/>"},
		{"other width splits", run, 2, 2, &w2, nil, nil,
			`<cols><col min="1" max="1" width="12.50" customWidth="true" style="3"/><col min="2" max="2" width="13" customWidth="1" style="3"/><col min="3" max="5" width="12.50" customWidth="true" style="3"/></cols>`},
		{"other style splits", run, 5, 5, nil, nil, &s4,
			`<cols><col min="1" max="4" width="12.50" customWidth="true" style="3"/><col min="5" max="5" width="12.50" customWidth="true" style="4"/></cols>`},
		{"computed width made custom", `<cols><col min="1" max="1" width="9"/></cols>`, 1, 1, &w9, nil, nil,
			`<cols><col min="1" max="1" width="9" customWidth="1"/></cols>`},
		{"hidden past the run", run, 6, 6, nil, &hide, nil,
			`<cols><col min="1" max="5" width="12.50" customWidth="true" style="3"/><col min="6" max="6" hidden="1"/></cols>`},
	} {
		got, err := SetColumns(c.cols, "", c.from, c.to, c.w, c.h, c.s)
		if err != nil || got != c.want {
			t.Errorf("%s: got %s, %v; want %s", c.name, got, err, c.want)
		}
	}
}
