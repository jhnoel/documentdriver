package edit

import (
	"errors"
	"testing"
)

// TestNextRunSkipsDeleted checks the new-ID rule of hunt3 finding 1:
// a run of new shape IDs starts one past the largest live ID and
// steps past every ID a deleted shape holds, the largest ID a deleted
// shape holds never counts, and a run past 4294967295 is ErrIDSpace.
func TestNextRunSkipsDeleted(t *testing.T) {
	for _, tc := range []struct {
		name    string
		largest uint32
		seen    bool
		deleted []uint32
		n       int
		want    uint32
		err     error
	}{
		{"no shapes", 0, false, nil, 1, 1, nil},
		{"marker max ignored", 5, true, []uint32{4294967295}, 1, 6, nil},
		{"step past markers", 5, true, []uint32{6, 7}, 1, 8, nil},
		{"run past a marker", 5, true, []uint32{8}, 3, 9, nil},
		{"run before a marker", 5, true, []uint32{9}, 3, 6, nil},
		{"live max", 4294967295, true, nil, 1, 0, ErrIDSpace},
		{"run too long", 4294967290, true, nil, 6, 0, ErrIDSpace},
		{"run fits", 4294967290, true, nil, 5, 4294967291, nil},
	} {
		idx := &shapeIndex{largest: tc.largest, seen: tc.seen, deleted: map[uint32]bool{}}
		for _, id := range tc.deleted {
			idx.deleted[id] = true
		}
		got, err := idx.nextRun(tc.n)
		if !errors.Is(err, tc.err) || got != tc.want {
			t.Errorf("%s: nextRun(%d) = %d, %v; want %d, %v", tc.name, tc.n, got, err, tc.want, tc.err)
		}
	}
}
