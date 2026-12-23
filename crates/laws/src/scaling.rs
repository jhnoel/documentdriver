//! The scaling laws: cost is linear in the document.
//!
//! The Go harness counts allocations. Counting them here would need an
//! allocator of our own, which is unsafe code; peak memory stands in for
//! them. It sees what a run holds at once and, because parsed trees are
//! never freed, every tree it parses, but not short-lived garbage.
use gostd::Result;
use std::time::{Duration, Instant};

/// SMALL is the small input's number of units.
pub const SMALL: usize = 1000;
/// LARGE is the large input's number of units.
pub const LARGE: usize = 4000;
/// MAX_RATIO bounds the peak memory of the large run against the small
/// one's. Linear work gives about LARGE/SMALL (4); quadratic gives 16.
pub const MAX_RATIO: f64 = 5.5;
/// MAX_TIME_RATIO bounds the time of the large run against the small
/// one's; it leaves room for noise the interleaving does not remove.
pub const MAX_TIME_RATIO: f64 = 8.0;
/// FLOOR_KB is the growth a large run may show whatever the small one
/// did: a ratio of two small numbers is noise.
pub const FLOOR_KB: u64 = 4096;
/// TIME_ROUNDS is the one fixed sample of time_scales: so many interleaved
/// small and large runs, the best of each compared once.
const TIME_ROUNDS: usize = 11;
/// CHILD tells a process child_report started what to measure: "<name>
/// <units>" for the memory a run needs, "<name> time" for its times.
const CHILD: &str = "LAWS_SCALES_CHILD";
/// REPORT starts the line that process gives its numbers on.
const REPORT: &str = "laws-report ";

/// Setup builds an input of n units and returns the operation to measure.
pub type Setup<'a> = &'a dyn Fn(usize) -> Result<Box<dyn Fn() -> Result<()>>>;

/// scales fails when run on LARGE units needs more than MAX_RATIO times
/// the memory it needs on SMALL ones. Each size runs in a process of its
/// own: this test binary again, on the test named test (its full path, as
/// the test runner prints it), which must reach this call. It measures on
/// Linux only.
pub fn scales(test: &str, name: &str, setup: Setup) {
    if let Some(what) = asked(name) {
        if let Some(n) = what.and_then(|n| n.parse().ok()) {
            report_peak(setup, n);
        }
        return;
    }
    if !cfg!(target_os = "linux") {
        return;
    }
    let [small, large] = [SMALL, LARGE].map(|n| peak_kb(test, name, n));
    println!("{name}: {SMALL} units {small} KiB, {LARGE} units {large} KiB");
    if let Some(e) = verdict(name, small, large) {
        panic!("{e}");
    }
}

/// verdict is the failure of name at peaks small and large, None when it
/// scales.
pub(crate) fn verdict(name: &str, small: u64, large: u64) -> Option<String> {
    let ratio = large as f64 / small.max(1) as f64;
    (large > FLOOR_KB && ratio > MAX_RATIO)
        .then(|| format!("{name} needs {ratio:.2} times the memory ({large} KiB against {small}) for {} times the input (budget {MAX_RATIO}): super-linear", LARGE / SMALL))
}

/// peak_kb is what a run on n units adds to the peak memory of a new
/// process, in KiB.
fn peak_kb(test: &str, name: &str, n: usize) -> u64 {
    child_report(test, name, &n.to_string())[0]
}

/// child_report runs this test binary again on test, to measure what of
/// name, and returns the numbers it reports.
fn child_report(test: &str, name: &str, what: &str) -> Vec<u64> {
    let exe = std::env::current_exe().expect("the test binary's path");
    // The child exits without dropping anything: its temporary files go
    // with this directory.
    let dir = crate::TempDir::new();
    let mut child = std::process::Command::new(exe);
    child
        .args(["--exact", test, "--nocapture", "--include-ignored"])
        .env(CHILD, format!("{name} {what}"))
        .env("TMPDIR", dir.path());
    let out = child.output().expect("the test binary runs");
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find_map(|l| l.split_once(REPORT));
    let (_, numbers) = line.unwrap_or_else(|| {
        panic!(
            "{name} ({what}): the child reported nothing (is {test} its test's path?): {text}{}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    numbers
        .split_whitespace()
        .map(|n| n.parse().expect("a number"))
        .collect()
}

/// asked reports what a child process is to measure of name; Some(None)
/// in a child asked for something else, None outside one.
fn asked(name: &str) -> Option<Option<String>> {
    let want = std::env::var(CHILD).ok()?;
    Some(
        want.strip_prefix(name)
            .and_then(|w| w.strip_prefix(' '))
            .map(String::from),
    )
}

/// report_peak is the child's side of peak_kb; it ends the process.
fn report_peak(setup: Setup, n: usize) -> ! {
    let run = setup(n).unwrap_or_else(|e| panic!("setup at {n}: {e}"));
    // Writing 5 sets the peak to what the process holds now (proc(5)).
    std::fs::write("/proc/self/clear_refs", "5").expect("the peak resets");
    let before = status_kb("VmRSS:");
    run().unwrap_or_else(|e| panic!("run at {n}: {e}"));
    println!("\n{REPORT}{}", status_kb("VmHWM:").saturating_sub(before));
    drop(run);
    std::process::exit(0)
}

/// status_kb is the number of KiB /proc/self/status gives for field.
fn status_kb(field: &str) -> u64 {
    let text = std::fs::read_to_string("/proc/self/status").expect("the process status");
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix(field))
        .expect("the field");
    line.trim()
        .trim_end_matches(" kB")
        .parse()
        .expect("a number of KiB")
}

/// time_scales checks that run's wall time grows linearly. It runs the
/// small and the large input interleaved, so both see the same machine
/// load, and compares the best time of each against MAX_TIME_RATIO, in a
/// process of its own (test is as for scales), which returns what the runs
/// never free. It measures only when LAWS_TIME_VERDICT=1: tests running
/// side by side move time ratios on linear work past the bound.
pub fn time_scales(test: &str, name: &str, setup: Setup) {
    if let Some(what) = asked(name) {
        if what.as_deref() == Some("time") {
            report_times(setup);
        }
        return;
    }
    if std::env::var("LAWS_TIME_VERDICT").as_deref() != Ok("1") {
        return;
    }
    let best = child_report(test, name, "time");
    let ratio = best[1] as f64 / best[0].max(1) as f64;
    println!(
        "{name}: best {} us at {SMALL} units, {} us at {LARGE}: time ratio {ratio:.2}",
        best[0], best[1]
    );
    assert!(
        ratio <= MAX_TIME_RATIO,
        "{name} takes {ratio:.2} times as long for {} times the input (bound {MAX_TIME_RATIO}): super-linear",
        LARGE / SMALL
    );
}

/// report_times is the child's side of time_scales; it ends the process.
fn report_times(setup: Setup) -> ! {
    let runs = [SMALL, LARGE].map(|n| {
        let run = setup(n).unwrap_or_else(|e| panic!("setup at {n}: {e}"));
        run().unwrap_or_else(|e| panic!("run at {n}: {e}"));
        run
    });
    let mut best = [Duration::MAX; 2];
    for _ in 0..TIME_ROUNDS {
        for (best, run) in best.iter_mut().zip(&runs) {
            let start = Instant::now();
            run().unwrap_or_else(|e| panic!("{e}"));
            *best = start.elapsed().min(*best);
        }
    }
    println!("\n{REPORT}{} {}", best[0].as_micros(), best[1].as_micros());
    drop(runs);
    std::process::exit(0)
}
