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
/// CHILD holds "<name> <units>" in a process peak_kb started.
const CHILD: &str = "LAWS_SCALES_CHILD";
/// PEAK starts the line that process reports its growth on.
const PEAK: &str = "laws-peak-kb ";

/// Setup builds an input of n units and returns the operation to measure.
pub type Setup<'a> = &'a dyn Fn(usize) -> Result<Box<dyn Fn() -> Result<()>>>;

/// scales fails when run on LARGE units needs more than MAX_RATIO times
/// the memory it needs on SMALL ones. Each size runs in a process of its
/// own: this test binary again, on the test named test (its full path, as
/// the test runner prints it), which must reach this call. It measures on
/// Linux only.
pub fn scales(test: &str, name: &str, setup: Setup) {
    if let Ok(want) = std::env::var(CHILD) {
        if let Some(n) = want.strip_prefix(&format!("{name} ")) {
            report_peak(setup, n.parse().expect("a number of units"));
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
    let exe = std::env::current_exe().expect("the test binary's path");
    let out = std::process::Command::new(exe).args(["--exact", test, "--nocapture", "--include-ignored"]).env(CHILD, format!("{name} {n}")).output().expect("the test binary runs");
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find_map(|l| l.split_once(PEAK));
    let (_, kb) = line.unwrap_or_else(|| panic!("{name} at {n}: the child reported nothing (is {test} its test's path?): {text}{}", String::from_utf8_lossy(&out.stderr)));
    kb.trim().parse().expect("a number of KiB")
}

/// report_peak is the child's side of peak_kb; it ends the process.
fn report_peak(setup: Setup, n: usize) -> ! {
    let run = setup(n).unwrap_or_else(|e| panic!("setup at {n}: {e}"));
    // Writing 5 sets the peak to what the process holds now (proc(5)).
    std::fs::write("/proc/self/clear_refs", "5").expect("the peak resets");
    let before = status_kb("VmRSS:");
    run().unwrap_or_else(|e| panic!("run at {n}: {e}"));
    println!("\n{PEAK}{}", status_kb("VmHWM:").saturating_sub(before));
    // Exiting drops nothing; the operation may hold temporary files.
    drop(run);
    std::process::exit(0)
}

/// status_kb is the number of KiB /proc/self/status gives for field.
fn status_kb(field: &str) -> u64 {
    let text = std::fs::read_to_string("/proc/self/status").expect("the process status");
    let line = text.lines().find_map(|l| l.strip_prefix(field)).expect("the field");
    line.trim().trim_end_matches(" kB").parse().expect("a number of KiB")
}

/// time_scales checks that run's wall time grows linearly. It runs the
/// small and the large input interleaved, so both see the same machine
/// load, and compares the best time of each against MAX_TIME_RATIO. It
/// measures only when LAWS_TIME_VERDICT=1: tests running side by side move
/// time ratios on linear work past the bound.
pub fn time_scales(name: &str, setup: Setup) {
    if std::env::var(CHILD).is_ok() || std::env::var("LAWS_TIME_VERDICT").as_deref() != Ok("1") {
        return;
    }
    let runs = [SMALL, LARGE].map(|n| {
        let run = setup(n).unwrap_or_else(|e| panic!("{name}: setup at {n}: {e}"));
        run().unwrap_or_else(|e| panic!("{name} at {n}: {e}"));
        run
    });
    let mut best = [Duration::MAX; 2];
    for _ in 0..TIME_ROUNDS {
        for (best, run) in best.iter_mut().zip(&runs) {
            let start = Instant::now();
            run().unwrap_or_else(|e| panic!("{name}: {e}"));
            *best = start.elapsed().min(*best);
        }
    }
    let ratio = best[1].as_secs_f64() / best[0].as_secs_f64().max(1e-9);
    println!("{name}: best {:?} at {SMALL} units, {:?} at {LARGE}: time ratio {ratio:.2}", best[0], best[1]);
    assert!(ratio <= MAX_TIME_RATIO, "{name} takes {ratio:.2} times as long for {} times the input (bound {MAX_TIME_RATIO}): super-linear", LARGE / SMALL);
}
