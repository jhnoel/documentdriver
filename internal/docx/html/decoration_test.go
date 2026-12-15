package html

import "testing"

// TestNestedDecorations checks that <u> and <s> nested in each other give
// both decorations, as read shows a run that is underlined and struck
// (<u><s>…</s></u>), while a span's text-decoration still sets the
// decorations outright and either element alone still writes the other
// switched off.
func TestNestedDecorations(t *testing.T) {
	for _, c := range []struct {
		in                string
		underline, strike bool
		resets            uint8
	}{
		{`<p><u><s>x</s></u></p>`, true, true, 4 | 8},
		{`<p><s><u>x</u></s></p>`, true, true, 4 | 8},
		{`<p><strike><u>x</u></strike></p>`, true, true, 4 | 8},
		{`<p><u>x</u></p>`, true, false, 4 | 8},
		{`<p><s>x</s></p>`, false, true, 4 | 8},
		{`<p><u><s style="text-decoration:none">x</s></u></p>`, false, false, 4 | 8},
		{`<p><u><span style="text-decoration:line-through">x</span></u></p>`, false, true, 4 | 8},
		{`<p><span style="text-decoration:underline"><s>x</s></span></p>`, true, true, 4 | 8},
	} {
		var got *Atom
		for _, it := range mustFragment(t, c.in, nil) {
			if it.Kind == ItemAtom && it.Atom.Text == "x" {
				got = &it.Atom
			}
		}
		if got == nil {
			t.Fatalf("%s: no atom x", c.in)
		}
		if got.Fmt.Underline != c.underline || got.Fmt.Strike != c.strike || got.Fmt.Resets&(4|8) != c.resets {
			t.Errorf("%s: underline %v strike %v resets %b, want %v %v %b", c.in,
				got.Fmt.Underline, got.Fmt.Strike, got.Fmt.Resets&(4|8), c.underline, c.strike, c.resets)
		}
	}
}
