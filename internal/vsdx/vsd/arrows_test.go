package vsd

import "testing"

// TestArrowStored checks the rows of ArrowStored: the four names give
// their index, every plain index 0 to 45 gives itself, and anything
// else (out of range, not plain decimal, not a name) is refused.
func TestArrowStored(t *testing.T) {
	for _, tc := range []struct {
		in, want string
		ok       bool
	}{
		{"none", "0", true}, {"triangle", "4", true}, {"stealth", "5", true}, {"dot", "10", true},
		{"0", "0", true}, {"1", "1", true}, {"4", "4", true}, {"13", "13", true}, {"45", "45", true},
		{"46", "", false}, {"-1", "", false}, {"013", "", false}, {"13.0", "", false},
		{"+3", "", false}, {" 3", "", false}, {"1e1", "", false}, {"", "", false}, {"Triangle", "", false},
	} {
		got, ok := ArrowStored(tc.in)
		if got != tc.want || ok != tc.ok {
			t.Errorf("ArrowStored(%q) = %q, %v; want %q, %v", tc.in, got, ok, tc.want, tc.ok)
		}
	}
}
