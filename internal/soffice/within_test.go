package soffice

import (
	"testing"
	"time"
)

// fixedDeadline is a Deadliner with a set deadline.
type fixedDeadline struct {
	at time.Time
	ok bool
}

// Deadline returns the set deadline.
func (d fixedDeadline) Deadline() (time.Time, bool) { return d.at, d.ok }

// TestWithin: the timeout is kept with no deadline or a far one, cut to
// end withinMargin before a near one, and never cut under withinFloor.
func TestWithin(t *testing.T) {
	now := time.Now()
	for _, c := range []struct {
		name     string
		d        fixedDeadline
		timeout  time.Duration
		min, max time.Duration
	}{
		{"no deadline", fixedDeadline{}, time.Minute, time.Minute, time.Minute},
		{"far deadline", fixedDeadline{now.Add(time.Hour), true}, time.Minute, time.Minute, time.Minute},
		{"near deadline", fixedDeadline{now.Add(40 * time.Second), true}, time.Minute, 25 * time.Second, 30 * time.Second},
		{"past deadline", fixedDeadline{now.Add(-time.Second), true}, time.Minute, withinFloor, withinFloor},
	} {
		got := Within(c.d, c.timeout)
		if got < c.min || got > c.max {
			t.Errorf("%s: got %s, want %s to %s", c.name, got, c.min, c.max)
		}
	}
	var _ Deadliner = t
}
