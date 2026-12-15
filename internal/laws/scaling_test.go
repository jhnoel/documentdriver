package laws

import (
	"errors"
	"sync"
	"testing"
)

// TestVerdict checks the scaling verdict, the absolute floor included:
// near-zero noise passes, linear work passes, and quadratic work fails
// whether its small run is large or tiny, as long as its large run is
// over the floor.
func TestVerdict(t *testing.T) {
	for _, c := range []struct {
		name         string
		small, large Cost
		fails        int
	}{
		// The -race flake: no allocation against one, a ratio of 16.
		{"noise", Cost{Bytes: 0, Mallocs: 0}, Cost{Bytes: 16, Mallocs: 1}, 0},
		{"zero", Cost{}, Cost{}, 0},
		{"at floor", Cost{Bytes: 1, Mallocs: 1}, Cost{Bytes: FloorBytes, Mallocs: FloorMallocs}, 0},
		{"linear", Cost{Bytes: 1 << 20, Mallocs: 10_000}, Cost{Bytes: 4 << 20, Mallocs: 40_000}, 0},
		{"quadratic", Cost{Bytes: 1 << 20, Mallocs: 10_000}, Cost{Bytes: 16 << 20, Mallocs: 160_000}, 2},
		// Quadratic from a tiny small run: both large measures pass
		// their floor, so the ratio of 16 still fails them.
		{"quadratic tiny", Cost{Bytes: 8 << 10, Mallocs: 10}, Cost{Bytes: 128 << 10, Mallocs: 160}, 2},
		// Just over the floor from nothing: judged by the ratio.
		{"over floor from zero", Cost{}, Cost{Bytes: FloorBytes + 1, Mallocs: FloorMallocs + 1}, 2},
		{"quadratic bytes only", Cost{Bytes: 1 << 20, Mallocs: 10}, Cost{Bytes: 16 << 20, Mallocs: 40}, 1},
	} {
		if got := verdict(c.name, c.small, c.large); len(got) != c.fails {
			t.Errorf("%s: %d failures %q, want %d", c.name, len(got), got, c.fails)
		}
	}
}

// TestMeasureCountsPooledObjects checks that Measure and MeasureMemory
// count an object the run takes from a sync.Pool as allocated, every
// time: a pool keeps // objects per P and across one garbage collection, so whether a run
// reuses one depended on which P the run landed on, and a scaling row
// whose operation takes a pooled 1 MB compressor (archive/zip's) measured
// it in some runs and not in others.
func TestMeasureCountsPooledObjects(t *testing.T) {
	const size = 1 << 20
	pool := sync.Pool{New: func() any { return new([size]byte) }}
	run := func() error {
		b, ok := pool.Get().(*[size]byte)
		if !ok {
			return errors.New("pool returned a foreign value")
		}
		b[0]++
		pool.Put(b)
		return nil
	}
	if err := run(); err != nil { // fill the pool, as a warm run does
		t.Fatal(err)
	}
	for i := range 20 {
		c, err := Measure(1, run)
		if err != nil {
			t.Fatal(err)
		}
		if c.Bytes < size {
			t.Fatalf("measure %d: %d bytes, want at least %d: a pooled object was reused across the measure", i, c.Bytes, size)
		}
		m, err := MeasureMemory(func(func(string)) error { return run() })
		if err != nil {
			t.Fatal(err)
		}
		if m.Alloc < size {
			t.Fatalf("memory measure %d: %d bytes allocated, want at least %d: a pooled object was reused across the measure", i, m.Alloc, size)
		}
	}
}
