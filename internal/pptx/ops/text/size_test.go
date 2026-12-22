package text

import "testing"

// TestSizeNotFinite checks that a run size that is not a finite number is
// not shown, and that sending the shown text back writes nothing.
func TestSizeNotFinite(t *testing.T) {
	for _, c := range []struct{ sz, want string }{
		{"NaN", `<p>t</p>`}, {"Inf", `<p>t</p>`}, {"-inf", `<p>t</p>`}, {"big", `<p>t</p>`},
		{"1250", `<p><span style="font-size:12.5pt">t</span></p>`},
	} {
		f := newFake(t, sp(`<p:txBody><a:bodyPr/><a:p><a:r><a:rPr sz="`+c.sz+`"/><a:t>t</a:t></a:r></a:p></p:txBody>`))
		if got := f.html(0); got != c.want {
			t.Errorf("sz %s: %s, want %s", c.sz, got, c.want)
		}
		mustSet(t, f, c.want)
		if f.replaces != 0 {
			t.Errorf("sz %s: identity set wrote", c.sz)
		}
	}
}
