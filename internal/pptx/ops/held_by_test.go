package ops

import (
	"maps"
	"strconv"
	"testing"
)

// rescanOwned is keepOwned as a scan of every edge until nothing changes.
func rescanOwned(owned map[string]string, edges []relEdge, key string) {
	for changed := true; changed; {
		changed = false
		for _, e := range edges {
			_, in := owned[e.src]
			if _, held := owned[e.target]; held && !in && e.target != key {
				delete(owned, e.target)
				changed = true
			}
		}
	}
}

// TestKeepOwned: keepOwned keeps the parts a scan repeated until nothing
// changes keeps, on small random graphs, and takes a long chain of parts.
func TestKeepOwned(t *testing.T) {
	x := uint64(12345)
	r := func(n uint64) uint64 {
		x ^= x << 13
		x ^= x >> 7
		x ^= x << 17
		return x % n
	}
	edge := func(src, target uint64) relEdge {
		return relEdge{src: strconv.FormatUint(src, 10), target: strconv.FormatUint(target, 10)}
	}
	for range 5000 {
		n := 2 + r(9)
		var edges []relEdge
		for range r(16) {
			edges = append(edges, edge(r(n), r(n)))
		}
		got := map[string]string{"0": ""}
		for i := uint64(1); i < n; i++ {
			if r(3) > 0 {
				got[strconv.FormatUint(i, 10)] = ""
			}
		}
		want := maps.Clone(got)
		keepOwned(got, edges, "0")
		rescanOwned(want, edges, "0")
		if !maps.Equal(got, want) {
			t.Fatalf("keepOwned keeps %v, want %v, for %v", got, want, edges)
		}
	}
	// A long chain, each part held by the next, the last from outside.
	const n = 50_000
	owned := map[string]string{}
	var edges []relEdge
	for i := range uint64(n) {
		owned[strconv.FormatUint(i, 10)] = ""
		edges = append(edges, edge(i+1, i))
	}
	keepOwned(owned, edges, "0")
	if _, ok := owned["0"]; !ok || len(owned) != 1 {
		t.Errorf("a chain held from outside keeps %d parts, want the slide alone", len(owned))
	}
}
