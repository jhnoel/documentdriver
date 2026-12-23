//! `fuzz [target]...`: sends seeded mutations of the repository's own files
//! through the parsers, and `fuzz --program <path> [target]...` whole
//! documents and plans through the built program. Nothing may panic, end by
//! a signal, take longer than a deadline or need more memory than a cap, and
//! each target has a few checks of its own (`targets`, `program`).
//!
//! A case is its target, `--seed` and number: the same ones give the same
//! input, so `--from N --count 1` runs one again, and `--save` writes it.

#![forbid(unsafe_code)]

mod badtext;
mod headers;
mod mutate;
mod parsers;
mod program;
mod seeds;
mod sheets;
mod targets;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: fuzz [--root <repository>] [--seed N] [--from N] [--count N] [--jobs N] [--show N] [--save <dir>] [--deadline N] [target]...
       fuzz --program <path> [--cases <dir>] [--filter text] [--headers] [--reasons] [--seed N]... [program|xlsxapply|badtext|headers|cmdline]...

--count   cases per target (default 2000), from number --from (default 0)
--jobs    cases at once (default: every core)
--show    faults to show per target (default 3)
--save    write the input of the faults into this directory
--deadline  the seconds a case may take (default 10, and 20 with --program)
--cases   the recorded cases to start from (default crates/parity/cases)
--filter  start from the recorded command lines that hold this text
--headers damage the zip headers of most packages too
--reasons print the commonest errors, to see how deep the cases get
";

/// The targets that run the program: over changed recorded cases, over
/// made-up workbooks, over applies on text that is not UTF-8, over packages
/// whose zip headers are damaged, and over changed command lines.
const PROGRAM: &str = "program";
const XLSX_APPLY: &str = "xlsxapply";
const BAD_TEXT: &str = "badtext";
const HEADERS: &str = "headers";
const CMDLINE: &str = "cmdline";
const PROGRAMS: [&str; 5] = [PROGRAM, XLSX_APPLY, BAD_TEXT, HEADERS, CMDLINE];

struct Options {
    root: PathBuf,
    seed: u64,
    from: u64,
    count: u64,
    show: u64,
    save: Option<PathBuf>,
    targets: Vec<String>,
    program: Option<PathBuf>,
    jobs: usize,
    filter: String,
    reasons: bool,
    headers: bool,
    cases: Option<PathBuf>,
    deadline: Option<u64>,
    /// This process runs the cases of its one target itself (`parsers`).
    worker: bool,
}

fn parse() -> Result<Options, String> {
    let mut o = Options {
        root: ".".into(),
        seed: 1,
        from: 0,
        count: 2000,
        show: 3,
        save: None,
        targets: Vec::new(),
        program: None,
        jobs: std::thread::available_parallelism().map_or(1, |n| n.get()),
        filter: String::new(),
        reasons: false,
        headers: false,
        cases: None,
        deadline: None,
        worker: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{a} needs a value"));
        let number = |s: String| {
            s.parse::<u64>()
                .map_err(|_| format!("{s:?} is not a number"))
        };
        match a.as_str() {
            "--root" => o.root = value()?.into(),
            "--seed" => o.seed = number(value()?)?,
            "--from" => o.from = number(value()?)?,
            "--count" => o.count = number(value()?)?,
            "--show" => o.show = number(value()?)?,
            "--save" => o.save = Some(value()?.into()),
            "--program" => o.program = Some(value()?.into()),
            "--jobs" => o.jobs = number(value()?)?.clamp(1, 64) as usize,
            "--cases" => o.cases = Some(value()?.into()),
            "--deadline" => o.deadline = Some(number(value()?)?),
            "--reasons" => o.reasons = true,
            "--headers" => o.headers = true,
            "--filter" => o.filter = value()?,
            "--worker" => o.worker = true,
            t if PROGRAMS.contains(&t) || targets::NAMES.contains(&t) || t == targets::FAULTY => {
                o.targets.push(a)
            }
            _ => {
                return Err(format!(
                    "unknown argument {a}; the targets are {}, and with --program {}",
                    targets::NAMES.join(", "),
                    PROGRAMS.join(", ")
                ));
            }
        }
    }
    let (all, kind): (&[&str], _) = match o.program {
        Some(_) => (&PROGRAMS, "runs without --program"),
        None => (targets::NAMES, "needs --program"),
    };
    if o.targets.is_empty() {
        o.targets = all.iter().map(|t| t.to_string()).collect();
    }
    let known = |t: &str| all.contains(&t) || o.program.is_none() && t == targets::FAULTY;
    match o.targets.iter().find(|t| !known(t)) {
        Some(t) => Err(format!("the target {t} {kind}")),
        None => Ok(o),
    }
}

/// Runs every target and returns the number of faults.
fn run(o: &Options) -> std::io::Result<u64> {
    if o.worker {
        return parsers::work(o, &o.targets[0]).map(|()| 0);
    }
    let mut faults = 0;
    for t in &o.targets {
        let n = match &o.program {
            Some(bin) => program::run(o, bin, t),
            None => parsers::run(o, t),
        };
        faults += n.map_err(|e| std::io::Error::new(e.kind(), format!("{t}: {e}")))?;
    }
    Ok(faults)
}

fn main() -> ExitCode {
    let done = parse()
        .map_err(|e| format!("{e}\n{USAGE}"))
        .and_then(|o| run(&o).map_err(|e| e.to_string()));
    match done {
        Ok(n) => ExitCode::from(u8::from(n > 0)),
        Err(e) => {
            eprintln!("fuzz: {e}");
            ExitCode::from(2)
        }
    }
}
