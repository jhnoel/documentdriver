package apply

import (
	"maps"
	"testing"
)

// lisByPairs is lis by comparing every pair of entries.
func lisByPairs(seq []int) map[int]bool {
	length, prev, best := make([]int, len(seq)), make([]int, len(seq)), -1
	for i := range seq {
		length[i], prev[i] = 1, -1
		for j := range i {
			if seq[j] < seq[i] && length[j]+1 > length[i] {
				length[i], prev[i] = length[j]+1, j
			}
		}
		if best < 0 || length[i] > length[best] {
			best = i
		}
	}
	out := map[int]bool{}
	for i := best; i >= 0; i = prev[i] {
		out[i] = true
	}
	return out
}

// TestLis marks the same entries as lisByPairs, for every sequence of up
// to six numbers below six, repeated ones too.
func TestLis(t *testing.T) {
	var check func(seq []int)
	check = func(seq []int) {
		if got, want := lis(seq), lisByPairs(seq); !maps.Equal(got, want) {
			t.Fatalf("lis(%v) = %v, want %v", seq, got, want)
		}
		if len(seq) == 6 {
			return
		}
		for x := range 6 {
			check(append(seq[:len(seq):len(seq)], x))
		}
	}
	check(nil)
}
