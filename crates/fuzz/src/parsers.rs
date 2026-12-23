//! Runs the parser targets. The cases run in worker processes, this program
//! started again under a memory cap: a stack overflow, an abort or a hang
//! ends the worker and not the run, and the trees `ooxml_tree` keeps for the
//! life of a process go with it.

use crate::mutate::{self, Rng};
use crate::{Options, seeds, targets};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

/// The seconds one input may take, without --deadline. The slowest take
/// milliseconds; the rest is for a busy machine.
const DEADLINE: u64 = 10;

/// The address space of a worker, in KiB. Systems that do not cap it
/// (macOS) ignore this.
const MAX_MEMORY: u64 = 1 << 20;

/// The cases of one worker.
const BATCH: u64 = 200;

/// The input of case `n`.
fn input(target: &str, seed: u64, n: u64, seeds: &seeds::Seeds) -> Vec<u8> {
    if target == targets::FAULTY {
        return n.to_string().into_bytes();
    }
    let (seeds, dict) = seeds;
    let mut r = Rng::new(seed, n);
    let start = r.pick(seeds).clone();
    // Most changes break a sheet's markup, and with it the search.
    let whole = target == "xlsxfind" && r.below(4) > 0;
    let b = if whole {
        start
    } else {
        mutate::mutate(&mut r, start, seeds, dict)
    };
    if seeds::is_text(target) {
        return String::from_utf8_lossy(&b).into_owned().into_bytes();
    }
    b
}

/// The worker: runs its cases and writes a line "start N" before each,
/// "fault N TEXT" for each fault and "end ERRORS", the number of inputs the
/// target refused.
pub fn work(o: &Options, target: &str) -> io::Result<()> {
    std::panic::set_hook(Box::new(|_| {})); // a panic is a fault, told below
    let seeds = seeds::load(&o.root, target, o.seed)?;
    let mut out = io::stdout().lock();
    let mut errors = 0;
    for n in o.from..o.from + o.count {
        writeln!(out, "start {n}")?;
        out.flush()?;
        let got = targets::outcome(target, &input(target, o.seed, n, &seeds));
        errors += u64::from(got.refused);
        for f in got.faults {
            writeln!(out, "fault {n} {}", f.replace('\n', " "))?;
        }
    }
    writeln!(out, "end {errors}")
}

/// What a worker told.
#[derive(Default)]
struct Told {
    /// The case it started last.
    last: Option<u64>,
    faults: Vec<(u64, String)>,
    /// The inputs refused, when it came to its end.
    errors: Option<u64>,
    /// How it ended when it did not.
    died: String,
}

/// Runs the cases `from..to` in a worker.
fn batch(o: &Options, target: &str, from: u64, to: u64) -> io::Result<Told> {
    let mut child = Command::new("/bin/sh")
        .args([
            "-c",
            &format!("ulimit -v {MAX_MEMORY} 2>/dev/null; exec \"$0\" \"$@\""),
        ])
        .arg(std::env::current_exe()?)
        .args(["--worker", target, "--root"])
        .arg(&o.root)
        .args(["--seed", &o.seed.to_string(), "--from", &from.to_string()])
        .args(["--count", &(to - from).to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let out = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("the worker has no pipe"))?;
    let (to_us, lines) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if to_us.send(line).is_err() {
                return;
            }
        }
    });
    let deadline = o.deadline.unwrap_or(DEADLINE);
    let mut told = Told::default();
    loop {
        let line = match lines.recv_timeout(Duration::from_secs(deadline)) {
            Ok(line) => line,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                child.kill()?;
                told.died = format!("no end after {deadline} s");
                break;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        let mut words = line.splitn(3, ' ');
        let (what, n) = (words.next(), words.next().and_then(|n| n.parse().ok()));
        match (what, n) {
            (Some("start"), Some(n)) => told.last = Some(n),
            (Some("fault"), Some(n)) => told
                .faults
                .push((n, words.next().unwrap_or("").to_string())),
            (Some("end"), Some(n)) => told.errors = Some(n),
            _ => return Err(io::Error::other(format!("the worker said {line:?}"))),
        }
    }
    let status = child.wait()?;
    if reader.join().is_err() {
        return Err(io::Error::other("the reader of a worker panicked"));
    }
    if told.errors.is_none() && told.died.is_empty() {
        told.died = format!("the process ended: {status}");
    }
    Ok(told)
}

/// Runs the cases `from..to`, in a new worker after each that ends one, and
/// returns the faults and the number of inputs the last worker refused. A case that ends a
/// worker counts only when it does so as the first of one: memory the cases
/// before it took is not its own.
fn cases(o: &Options, target: &str, from: u64, to: u64) -> io::Result<(Vec<(u64, String)>, u64)> {
    let (mut faults, mut at) = (Vec::new(), from);
    while at < to {
        let told = batch(o, target, at, to)?;
        if let Some(n) = told.errors {
            faults.extend(told.faults);
            return Ok((faults, n));
        }
        let Some(last) = told.last else {
            return Err(io::Error::other(format!(
                "a worker did not start: {}",
                told.died
            )));
        };
        faults.extend(told.faults.into_iter().filter(|(n, _)| *n < last));
        if last == at {
            faults.push((last, told.died));
            at += 1;
        } else {
            at = last;
        }
    }
    Ok((faults, 0))
}

/// Writes the input of a fault into a directory.
fn save(o: &Options, dir: &Path, target: &str, n: u64) -> io::Result<()> {
    let seeds = seeds::load(&o.root, target, o.seed)?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(
        dir.join(format!("{target}-{}-{n}", o.seed)),
        input(target, o.seed, n, &seeds),
    )
}

/// Runs one target and returns the number of faults.
pub fn run(o: &Options, target: &str) -> io::Result<u64> {
    let (next, end) = (AtomicU64::new(o.from), o.from + o.count);
    let all: Mutex<(Vec<(u64, String)>, u64)> = Mutex::default();
    let one = || -> io::Result<()> {
        loop {
            let from = next.fetch_add(BATCH, Ordering::Relaxed);
            if from >= end {
                return Ok(());
            }
            let (faults, errors) = cases(o, target, from, end.min(from + BATCH))?;
            let mut all = all.lock().unwrap_or_else(|p| p.into_inner());
            all.0.extend(faults);
            all.1 += errors;
        }
    };
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..o.jobs).map(|_| s.spawn(one)).collect();
        threads.into_iter().try_for_each(|t| {
            t.join()
                .unwrap_or_else(|_| Err(io::Error::other("a thread of the harness panicked")))
        })
    })?;
    let (mut faults, errors) = all.into_inner().unwrap_or_else(|p| p.into_inner());
    faults.sort();
    for (n, what) in faults.iter().take(o.show as usize) {
        println!("{target} {n}: {what}");
        if let Some(dir) = &o.save {
            save(o, dir, target, *n)?;
        }
    }
    println!(
        "{target}: {} cases, {errors} refused, {} faults",
        o.count,
        faults.len()
    );
    Ok(faults.len() as u64)
}
