//! `difffuzz --go <path> <target>...`: sends the same seeded mutations
//! through the Go engine and this port, and compares the results, the error
//! texts and the output bytes. Build the Go side with
//! `tools/difffuzz/build.sh <path>`.
//!
//! `difffuzz --go-program <path> --program <path> program` does the same with
//! the two `documentdriver` programs: it mutates the documents and plans of
//! the recorded cases of `crates/parity` and compares the exit code, both
//! streams and every file written. `xlsxapply` is the same over made-up
//! workbooks and plans that change many places in them.
//! `headers` applies the recorded plans to packages whose zip headers are
//! damaged, and has the port open every package it wrote.
//!
//! The arenas of `ooxml_tree` live as long as the process, so memory grows
//! with the number of cases; a long run is several runs with `--from`.

#![forbid(unsafe_code)]

mod badtext;
mod headers;
mod mutate;
mod program;
mod seeds;
mod sheets;
mod targets;

use mutate::Rng;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

const USAGE: &str = "usage: difffuzz --go <path> [--root <repository>] [--seed N] [--from N] [--count N] [--show N] [--save <dir>] [target]...
       difffuzz --go-program <path> --program <path> [--jobs N] [--filter text] [--seed N]... program|xlsxapply|badtext|headers

--count  cases per target (default 2000), from number --from (default 0)
--show   differences to explain per target (default 3)
--save   write the input of every difference into this directory
--jobs   cases at once (default 3)
--filter start from the recorded command lines that hold this text
--cases  the recorded cases to start from (default crates/parity/cases)
--headers damage the zip headers of most packages too
--reasons print the commonest errors, to see how deep the cases get
";

/// An input one side takes this long over is reported.
const SLOW: Duration = Duration::from_secs(2);

/// The targets that run whole programs: over changed recorded cases,
/// over made-up workbooks, and over applies on text that is not UTF-8.
const PROGRAM: &str = "program";
const XLSX_APPLY: &str = "xlsxapply";
const BAD_TEXT: &str = "badtext";
const HEADERS: &str = "headers";

/// Reports whether a target runs whole programs.
fn is_program(target: &str) -> bool {
    matches!(target, PROGRAM | XLSX_APPLY | BAD_TEXT | HEADERS)
}

struct Options {
    go: PathBuf,
    root: PathBuf,
    seed: u64,
    from: u64,
    count: u64,
    show: u64,
    save: Option<PathBuf>,
    targets: Vec<String>,
    go_program: Option<PathBuf>,
    program: Option<PathBuf>,
    jobs: usize,
    filter: String,
    reasons: bool,
    headers: bool,
    cases: Option<PathBuf>,
}

fn parse() -> Result<Options, String> {
    let mut o = Options {
        go: PathBuf::new(),
        root: ".".into(),
        seed: 1,
        from: 0,
        count: 2000,
        show: 3,
        save: None,
        targets: Vec::new(),
        go_program: None,
        program: None,
        jobs: 3,
        filter: String::new(),
        reasons: false,
        headers: false,
        cases: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{a} needs a value"));
        let number = |s: String| {
            s.parse::<u64>()
                .map_err(|_| format!("{s:?} is not a number"))
        };
        match a.as_str() {
            "--go" => o.go = value()?.into(),
            "--root" => o.root = value()?.into(),
            "--seed" => o.seed = number(value()?)?,
            "--from" => o.from = number(value()?)?,
            "--count" => o.count = number(value()?)?,
            "--show" => o.show = number(value()?)?,
            "--save" => o.save = Some(value()?.into()),
            "--go-program" => o.go_program = Some(value()?.into()),
            "--program" => o.program = Some(value()?.into()),
            "--jobs" => o.jobs = number(value()?)?.clamp(1, 64) as usize,
            "--cases" => o.cases = Some(value()?.into()),
            "--reasons" => o.reasons = true,
            "--headers" => o.headers = true,
            "--filter" => o.filter = value()?,
            t if is_program(t) || targets::NAMES.contains(&t) => o.targets.push(a),
            _ => {
                return Err(format!(
                    "unknown argument {a}; the targets are {}, {PROGRAM}, {XLSX_APPLY}, {BAD_TEXT} and {HEADERS}",
                    targets::NAMES.join(", ")
                ));
            }
        }
    }
    if o.targets.is_empty() {
        o.targets = targets::NAMES.iter().map(|t| t.to_string()).collect();
    }
    if o.go.as_os_str().is_empty() && o.targets.iter().any(|t| !is_program(t)) {
        return Err("--go is missing".into());
    }
    Ok(o)
}

/// The running Go side.
struct Go {
    child: Child,
    to: BufWriter<ChildStdin>,
    from: BufReader<ChildStdout>,
}

impl Go {
    fn start(path: &PathBuf) -> std::io::Result<Go> {
        let mut child = Command::new(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let (Some(to), Some(from)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(std::io::Error::other("the Go side has no pipes"));
        };
        Ok(Go {
            child,
            to: BufWriter::new(to),
            from: BufReader::new(from),
        })
    }
    fn ask(&mut self, target: &str, b: &[u8]) -> std::io::Result<Vec<u8>> {
        self.to.write_all(&[target.len() as u8])?;
        self.to.write_all(target.as_bytes())?;
        self.to.write_all(&(b.len() as u32).to_le_bytes())?;
        self.to.write_all(b)?;
        self.to.flush()?;
        let mut len = [0; 4];
        self.from.read_exact(&mut len)?;
        let mut out = vec![0; u32::from_le_bytes(len) as usize];
        self.from.read_exact(&mut out)?;
        Ok(out)
    }
}

impl Drop for Go {
    fn drop(&mut self) {
        let _ = self.child.kill(); // it may have ended already
        let _ = self.child.wait();
    }
}

/// Both outcomes around their first difference.
fn explain(go: &[u8], rust: &[u8]) -> String {
    let at = go.iter().zip(rust).take_while(|(a, b)| a == b).count();
    let near = |b: &[u8]| {
        String::from_utf8_lossy(&b[at.saturating_sub(80)..b.len().min(at + 120)]).into_owned()
    };
    format!(
        "  first difference at byte {at} (go has {}, rust {})\n  go:   {:?}\n  rust: {:?}",
        go.len(),
        rust.len(),
        near(go),
        near(rust)
    )
}

/// Reports whether two outcomes are the same, but for two known differences
/// that no caller shows. A part name that is not UTF-8 has U+FFFD where Go
/// has its bytes (the archive that follows is compared by its hash). And a
/// corrupt or cut DEFLATE stream has the same error, but may hand out a few
/// more or fewer bytes before it, which every caller drops.
fn same(target: &str, go: &[u8], rust: &[u8]) -> bool {
    if go == rust {
        return true;
    }
    let split = |b: &[u8]| {
        b.windows(7)
            .rposition(|w| w == b"error: ")
            .unwrap_or(b.len())
    };
    match target {
        "zip" => gostd::fmt::s_bytes(go).as_bytes() == rust,
        "inflate" => {
            let ((g, ge), (r, re)) = (go.split_at(split(go)), rust.split_at(split(rust)));
            !ge.is_empty()
                && ge == re
                && g.len().abs_diff(r.len()) <= 258
                && (g.starts_with(r) || r.starts_with(g))
        }
        _ => false,
    }
}

/// Runs one target and returns the number of differences.
fn run(o: &Options, target: &str) -> std::io::Result<u64> {
    let (seeds, dict) = seeds::load(&o.root, target, o.seed)?;
    let mut go = Go::start(&o.go)?;
    let (mut differ, mut errors) = (0, 0);
    for n in o.from..o.from + o.count {
        let mut r = Rng::new(o.seed, n);
        let seed = r.pick(&seeds).clone();
        // Most changes break a sheet's markup, and with it the search.
        let whole = target == "xlsxfind" && r.below(4) > 0;
        let mut b = if whole {
            seed
        } else {
            mutate::mutate(&mut r, seed, &seeds, dict)
        };
        if seeds::is_text(target) {
            b = String::from_utf8_lossy(&b).into_owned().into_bytes();
        }
        let start = Instant::now();
        let want = match go.ask(target, &b) {
            Ok(want) => want,
            Err(e) => {
                go = Go::start(&o.go)?;
                format!("the Go side ended: {e}").into_bytes()
            }
        };
        let middle = Instant::now();
        let got = targets::outcome(target, &b);
        let (go_time, rust_time) = (middle - start, middle.elapsed());
        if go_time.max(rust_time) > SLOW {
            println!("{target} {n}: slow: go {go_time:?}, rust {rust_time:?}");
        }
        errors += u64::from(want.windows(7).any(|w| w == b"error: "));
        if same(target, &want, &got) && !want.starts_with(b"panic: ") {
            continue;
        }
        differ += 1;
        if differ <= o.show {
            println!(
                "{target} {n} ({} bytes):\n{}",
                b.len(),
                explain(&want, &got)
            );
        }
        if let Some(dir) = &o.save {
            std::fs::create_dir_all(dir)?;
            std::fs::write(dir.join(format!("{target}-{}-{n}", o.seed)), &b)?;
        }
    }
    println!(
        "{target}: {} cases from {} seeds, {errors} end in an error, {differ} differ",
        o.count,
        seeds.len()
    );
    Ok(differ)
}

fn main() -> ExitCode {
    let o = match parse() {
        Ok(o) => o,
        Err(e) => {
            eprint!("difffuzz: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if o.targets.iter().any(|t| !is_program(t)) {
        std::panic::set_hook(Box::new(|_| {})); // a panic is an outcome
    }
    let mut differ = 0;
    for t in &o.targets {
        match if is_program(t) {
            program::run(&o, t)
        } else {
            run(&o, t)
        } {
            Ok(n) => differ += n,
            Err(e) => {
                eprintln!("difffuzz: {t}: {e}");
                return ExitCode::from(2);
            }
        }
    }
    ExitCode::from(u8::from(differ > 0))
}
