package edit

import (
	"slices"
	"testing"
)

// TestRunEnds: a run ends where the next paragraph is not kept, or not
// just after the one before it.
func TestRunEnds(t *testing.T) {
	for _, c := range []struct{ moves, want []int }{
		{nil, []int{}},
		{[]int{0}, []int{0}},
		{[]int{1, 2, 3}, []int{2, 2, 2}},
		{[]int{0, 2, 3, -1, 4, 5}, []int{0, 2, 2, 3, 5, 5}},
		{[]int{0, 1, -1, -1}, []int{1, 1, 2, 3}},
		{[]int{2, 1, 0}, []int{0, 1, 2}},
	} {
		if got := runEnds(c.moves); !slices.Equal(got, c.want) {
			t.Errorf("runEnds(%v) = %v, want %v", c.moves, got, c.want)
		}
	}
}
