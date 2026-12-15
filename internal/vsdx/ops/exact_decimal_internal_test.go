package ops

import (
	"strconv"
	"testing"
)

// TestExactShift checks exactShift's rows (exact sums in the shortest
// decimal, refusals of what is not a plain decimal) and its round
// trip: for plain decimals v, a and b, shifting v by a - b and back by
// b - a gives v in its shortest form, the law group.create then
// group.ungroup relies on (hunt3 finding 10).
func TestExactShift(t *testing.T) {
	for _, tc := range []struct {
		v, plus, minus, want string
		ok                   bool
	}{
		{"3.631840585988066", "0", "0", "3.631840585988066", true},
		{"0.1", "0.2", "0", "0.3", true},
		{"1.5", "0", "1.5", "0", true},
		{"-0.25", "0", "0.5", "-0.75", true},
		{"2.50", "0", "0", "2.5", true},
		{"1E-3", "0", "0", "", false},
		{"1/3", "0", "0", "", false},
		{"", "0", "0", "", false},
		{"-", "0", "0", "", false},
		{"1.2.3", "0", "0", "", false},
		{"0.12345678901234567890123456789012345678901", "0", "0", "", false},
	} {
		got, ok := exactShift(tc.v, tc.plus, tc.minus)
		if got != tc.want || ok != tc.ok {
			t.Errorf("exactShift(%q, %q, %q) = %q, %v; want %q, %v", tc.v, tc.plus, tc.minus, got, ok, tc.want, tc.ok)
		}
	}
	// Round trip over a deterministic spread of 17-digit values.
	x := 0.1
	for i := range 2000 {
		x = x*3.7 + 0.123456789
		for x > 20 {
			x -= 19.75
		}
		v := strconv.FormatFloat(x, 'f', -1, 64)
		a := strconv.FormatFloat(x/(float64(i%7)+1.3), 'f', -1, 64)
		b := strconv.FormatFloat(x/3.1, 'f', -1, 64)
		there, ok := exactShift(v, a, b)
		if !ok {
			t.Fatalf("exactShift(%q, %q, %q) refused", v, a, b)
		}
		back, ok := exactShift(there, b, a)
		if !ok || back != v {
			t.Fatalf("round trip of %q by %q - %q: %q, %v", v, a, b, back, ok)
		}
	}
}
