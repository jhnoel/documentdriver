use crate::*;
use gostd::time::{Duration, HOUR, MINUTE, SECOND, Time, now};

/// A Deadliner with a set deadline.
struct FixedDeadline(Option<Time>);

impl Deadliner for FixedDeadline {
    fn deadline(&self) -> Option<Time> {
        self.0
    }
}

/// The timeout is kept with no deadline or a far one, cut to end
/// WITHIN_MARGIN before a near one, and never cut under WITHIN_FLOOR.
#[test]
fn test_within() {
    let after = |d: Duration| Some(now().add(d));
    for (name, at, min, max) in [
        ("no deadline", None, MINUTE, MINUTE),
        ("far deadline", after(HOUR), MINUTE, MINUTE),
        (
            "near deadline",
            after(40 * SECOND),
            25 * SECOND,
            30 * SECOND,
        ),
        ("past deadline", after(-SECOND), WITHIN_FLOOR, WITHIN_FLOOR),
    ] {
        let got = within(&FixedDeadline(at), MINUTE);
        assert!(
            (min..=max).contains(&got),
            "{name}: got {got}, want {min} to {max}"
        );
    }
}
