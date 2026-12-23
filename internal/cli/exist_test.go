package cli

import (
	"strconv"
	"testing"
)

// TestExist checks the hint for none, some and more than a hint lists.
func TestExist(t *testing.T) {
	ids := make([]string, 25)
	for i := range ids {
		ids[i] = "p" + strconv.Itoa(i)
	}
	for _, c := range []struct {
		n    int
		want string
	}{
		{0, "the file has no pages"},
		{2, "pages of the file: p0, p1"},
		{25, "pages of the file: p0, p1, p2, p3, p4, p5, p6, p7, p8, p9, p10, p11, p12, p13, p14, p15, p16, p17, p18, p19, ... (25 in all)"},
	} {
		if got := Exist("pages", ids[:c.n]); got != c.want {
			t.Errorf("Exist of %d = %q, want %q", c.n, got, c.want)
		}
	}
}
