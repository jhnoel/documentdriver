//! The one place fresh identifiers and the wall clock come from. Operations
//! take a Source from their transaction and never call a random or clock
//! API themselves, so a run with a fixed seed and clock is byte-for-byte
//! reproducible.
#![forbid(unsafe_code)]

use gostd::time::{self, Time};
use std::cell::{Cell, OnceCell};
use std::rc::Rc;

/// Produces fresh values for the output. Shared as `Rc<dyn Source>`.
pub trait Source {
    /// Returns a new version-4 GUID in the braced upper-case form
    /// PowerPoint writes, such as {1B4E28BA-2FA1-4D3B-A3A4-6A1F4E0C9A11}.
    fn guid(&self) -> String;
    /// Returns the time to stamp into the output (revision dates).
    fn now(&self) -> Time;
}

/// Returns the production source of one run: crypto-random GUIDs and the
/// real clock, read once ([`for_run`]).
pub fn default() -> Rc<dyn Source> {
    for_run(None)
}

/// Returns the source of one run of the program: that of given, or the
/// production one, with its clock read once, when it is first asked for.
/// Everything a run stamps then has the same time, however long it takes.
pub fn for_run(given: Option<Rc<dyn Source>>) -> Rc<dyn Source> {
    Rc::new(Run {
        source: given.unwrap_or_else(|| Rc::new(System)),
        now: OnceCell::new(),
    })
}

struct Run {
    source: Rc<dyn Source>,
    now: OnceCell<Time>,
}

impl Source for Run {
    /// Returns a fresh GUID of the source.
    fn guid(&self) -> String {
        self.source.guid()
    }

    /// Returns the time of the source when now was first called.
    fn now(&self) -> Time {
        *self.now.get_or_init(|| self.source.now())
    }
}

/// Returns a source for tests whose clock is a day later on each reading,
/// from clock on: a run that reads it twice shows it.
pub fn advancing(clock: Time) -> Rc<dyn Source> {
    Rc::new(Advancing {
        ids: fixed(1, clock),
        days: Cell::new(0),
    })
}

struct Advancing {
    ids: Rc<dyn Source>,
    days: Cell<i64>,
}

impl Source for Advancing {
    /// Returns the next deterministic GUID.
    fn guid(&self) -> String {
        self.ids.guid()
    }

    /// Returns the clock, a day later than the last time.
    fn now(&self) -> Time {
        let days = self.days.replace(self.days.get() + 1);
        self.ids.now().add_date(0, 0, days)
    }
}

struct System;

impl Source for System {
    /// Returns a fresh crypto-random GUID in braced upper-case form.
    fn guid(&self) -> String {
        let mut b = [0; 16];
        if let Err(e) = gostd::rand::fill(&mut b) {
            panic!("ids: no system randomness: {e}");
        }
        format(b)
    }

    /// Returns the current UTC time.
    fn now(&self) -> Time {
        time::now().utc()
    }
}

/// Returns a deterministic source: its GUIDs are a pure function of seed
/// and call order, and now always returns clock.
pub fn fixed(seed: i64, clock: Time) -> Rc<dyn Source> {
    Rc::new(Fixed {
        seed,
        n: Cell::new(0),
        clock: clock.utc(),
    })
}

struct Fixed {
    seed: i64,
    n: Cell<u64>,
    clock: Time,
}

impl Source for Fixed {
    /// Returns the next deterministic GUID derived from the seed and call order.
    fn guid(&self) -> String {
        let n = self.n.get();
        self.n.set(n + 1);
        let mut input = [0; 16];
        input[..8].copy_from_slice(&self.seed.to_be_bytes());
        input[8..].copy_from_slice(&n.to_be_bytes());
        let sum = gostd::hash::sha256(&input);
        let mut b = [0; 16];
        b.copy_from_slice(&sum[..16]);
        format(b)
    }

    /// Returns the fixed clock time.
    fn now(&self) -> Time {
        self.clock
    }
}

/// Renders 16 bytes as a version-4 GUID string.
fn format(mut b: [u8; 16]) -> String {
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let h = gostd::hex::encode_to_string(&b).to_ascii_uppercase();
    format!(
        "{{{}-{}-{}-{}-{}}}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether s has the form {8-4-4-4-12} of a version-4 GUID.
    fn is_guid(s: &str) -> bool {
        let b = s.as_bytes();
        s.len() == 38
            && b.iter().enumerate().all(|(i, c)| match i {
                0 => *c == b'{',
                37 => *c == b'}',
                9 | 14 | 19 | 24 => *c == b'-',
                15 => *c == b'4',
                20 => b"89AB".contains(c),
                _ => matches!(c, b'0'..=b'9' | b'A'..=b'F'),
            })
    }

    #[test]
    fn fixed_is_reproducible() {
        let clock = time::date(2026, 1, 2, 3, 4, 5, 0);
        let (a, b) = (fixed(7, clock), fixed(7, clock));
        let mut seen = std::collections::HashSet::new();
        for _ in 0..50 {
            let x = a.guid();
            assert_eq!(x, b.guid());
            assert!(is_guid(&x), "{x}");
            assert!(seen.insert(x));
        }
        assert!(a.now().equal(clock));
        assert_ne!(fixed(8, clock).guid(), fixed(7, clock).guid());
    }

    #[test]
    fn a_run_reads_the_clock_once() {
        let clock = time::date(2026, 1, 2, 3, 4, 5, 0);
        let source = advancing(clock);
        let run = for_run(Some(source.clone()));
        assert!(run.now().equal(clock) && run.now().equal(clock));
        assert!(!source.now().equal(clock));
        assert_ne!(run.guid(), run.guid());
    }

    #[test]
    fn default_is_random() {
        let s = default();
        let (a, b) = (s.guid(), s.guid());
        assert!(is_guid(&a) && a != b, "{a} {b}");
        assert!(s.now().unix() > 1_700_000_000);
    }
}
