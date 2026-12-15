package soffice

import "time"

// withinMargin is how long before a test binary's deadline a Run bounded
// by Within ends, so that the run's own timeout error, which names the
// command, comes before go test kills the binary and its stack dump.
const withinMargin = 10 * time.Second

// withinFloor is the shortest timeout Within returns, so that a run late
// in a test still starts and fails with a timeout of its own.
const withinFloor = time.Second

// Deadliner is what Within reads of a test: *testing.T and *testing.B
// (Deadline reports the go test -timeout deadline, if any).
type Deadliner interface {
	// Deadline reports when the test binary will be killed, and whether
	// it has such a deadline.
	Deadline() (time.Time, bool)
}

// Within returns timeout cut to end withinMargin before t's deadline
// (but never under withinFloor), for tests to pass to Run: a run that
// would outlast go test -timeout then fails as a timeout of its own, and
// its process group is killed by Run rather than left to the watchdog.
func Within(t Deadliner, timeout time.Duration) time.Duration {
	deadline, ok := t.Deadline()
	if !ok {
		return timeout
	}
	left := time.Until(deadline) - withinMargin
	if left < withinFloor {
		left = withinFloor
	}
	return min(timeout, left)
}
