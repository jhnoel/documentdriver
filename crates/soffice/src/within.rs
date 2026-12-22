use gostd::time::{Duration, SECOND, Time, now};

/// withinMargin is how long before a test binary's deadline a Run bounded
/// by Within ends, so that the run's own timeout error, which names the
/// command, comes before go test kills the binary and its stack dump.
pub(crate) const WITHIN_MARGIN: Duration = 10 * SECOND;

/// withinFloor is the shortest timeout Within returns, so that a run late
/// in a test still starts and fails with a timeout of its own.
pub(crate) const WITHIN_FLOOR: Duration = SECOND;

/// Deadliner is what Within reads of a test: *testing.T and *testing.B
/// (Deadline reports the go test -timeout deadline, if any).
pub trait Deadliner {
    /// Deadline reports when the test binary will be killed, and whether
    /// it has such a deadline.
    fn deadline(&self) -> Option<Time>;
}

/// Within returns timeout cut to end withinMargin before t's deadline
/// (but never under withinFloor), for tests to pass to Run: a run that
/// would outlast go test -timeout then fails as a timeout of its own, and
/// its process group is killed by Run rather than left to the watchdog.
pub fn within(t: &dyn Deadliner, timeout: Duration) -> Duration {
    let Some(deadline) = t.deadline() else {
        return timeout;
    };
    let left = deadline.sub(now()).saturating_sub(WITHIN_MARGIN);
    timeout.min(left.max(WITHIN_FLOOR))
}
