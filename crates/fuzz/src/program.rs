//! The whole-program targets: a recorded command line (`crates/parity`) with
//! one of its inputs mutated, or a made-up case (`sheets`), run by the built
//! program.

use crate::Options;
use crate::mutate::{self, Rng};
use gostd::zip::{FileHeader, Reader, Writer};
use parity::{Case, Store};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The seconds the program may take over a case, without --deadline.
const DEADLINE: u64 = 20;

/// The address space the program may use, in KiB. Systems that do not cap it
/// (macOS) ignore this.
const MAX_MEMORY: u64 = 4 << 20;

/// The largest package written into a scratch directory.
const MAX_INPUT: usize = 8 << 20;

/// What a run left behind.
struct Outcome {
    status: String,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
}

impl Outcome {
    /// Reports whether the program did what it was asked.
    fn ok(&self) -> bool {
        self.status.ends_with(": 0")
    }

    /// Where the program crashed, or that it took too long.
    fn crash(&self) -> Option<String> {
        let text = String::from_utf8_lossy(&self.stderr);
        if let Some(at) = text.find("panicked at ") {
            let place: Vec<_> = text[at + 12..].lines().take(2).collect();
            return Some(place.join(" "));
        }
        if self.status == TOO_LONG || self.status.contains("signal") {
            return Some(self.status.clone());
        }
        None
    }

    /// An answer with the code internal, which is right for no input. One
    /// the list of known ones holds is shown and not counted.
    fn blames_itself(&self) -> Option<String> {
        let text = String::from_utf8_lossy(&self.stderr);
        if !text.contains("\"code\":\"internal\"") {
            return None;
        }
        let start = if known(&self.stderr) { KNOWN } else { "" };
        Some(format!("{start}code internal: {}", reason(&self.stderr)))
    }

    /// What is wrong with the exit code and the streams by the contract
    /// (docs/contract.md, Output and exit codes).
    /// `help` with several topics prints the ones it has, and the hidden
    /// `pptx debug` is no part of the contract.
    fn misanswers(&self, args: &[String]) -> Option<String> {
        if args.iter().any(|a| a == "debug") {
            return None;
        }
        if self.ok() {
            return (!self.stderr.is_empty()).then(|| "exit 0 with text on stderr".into());
        }
        if !self.status.ends_with(": 1") && !self.status.ends_with(": 2") {
            return Some(format!("ended with {}", self.status));
        }
        if !self.stdout.is_empty() && !args.iter().any(|a| a == "help") {
            return Some("a refusal with text on stdout".into());
        }
        let text = String::from_utf8_lossy(&self.stderr);
        match gostd::json::parse(text.as_bytes()) {
            Ok(gostd::json::Value::Object(o)) if o.contains_key("errors") => None,
            _ => Some("a refusal without an errors object".into()),
        }
    }
}

/// The answers that wait for a fix, because they have the code internal or
/// left a file behind: a line is text of the message. A fix takes its line
/// out; the list only shrinks.
const KNOWN_FAULTS: &str = include_str!("known_faults.txt");

/// Reports whether an answer is one of KNOWN_FAULTS.
fn known(stderr: &[u8]) -> bool {
    let text = String::from_utf8_lossy(stderr);
    let mut lines = KNOWN_FAULTS.lines();
    lines.any(|l| !l.is_empty() && text.contains(l))
}

/// What starts the name of a finding that is known and no fault.
const KNOWN: &str = "known, not counted: ";

/// The status of a run that was ended at the deadline.
const TOO_LONG: &str = "no end after the deadline";

/// The cases to start from: every one that reads a file or a plan and
/// succeeds.
fn seeds(store: &Store, filter: &str) -> io::Result<Vec<Case>> {
    let mut cases = store.load().map_err(io::Error::other)?;
    cases.retain(|c| {
        c.exit == 0
            && !c.soffice
            && !(c.inputs.is_empty() && c.stdin.is_none())
            && c.command_line().contains(filter)
    });
    if cases.is_empty() {
        return Err(io::Error::other("no cases: is --root the repository?"));
    }
    Ok(cases)
}

/// The recorded command lines that succeed, for the `cmdline` target.
fn command_lines(store: &Store, filter: &str) -> io::Result<Vec<Case>> {
    let mut cases = store.load().map_err(io::Error::other)?;
    cases.retain(|c| c.exit == 0 && !c.soffice && c.command_line().contains(filter));
    if cases.is_empty() {
        return Err(io::Error::other(
            "no recorded command line holds the filter",
        ));
    }
    Ok(cases)
}

/// A recorded command line with one or two of its arguments changed, and
/// its inputs as they are.
fn arguments(r: &mut Rng, cases: &[Case], store: &Store) -> io::Result<(Case, Inputs)> {
    let mut c = r.pick(cases).clone();
    let mut inputs = BTreeMap::new();
    for (name, h) in &c.inputs {
        inputs.insert(name.clone(), store.blob(h)?);
    }
    let stdin = c.stdin.as_ref().map(|h| store.blob(h)).transpose()?;
    for _ in 0..1 + r.below(3) / 2 {
        let i = r.below(c.args.len() + 1);
        let other = r.pick(cases);
        let word = match r.below(3) {
            0 => (*r.pick(WORDS)).to_string(),
            _ if other.args.is_empty() => String::new(),
            _ => r.pick(&other.args).clone(),
        };
        let Some(arg) = c.args.get_mut(i) else {
            c.args.push(word);
            continue;
        };
        match r.below(6) {
            0 => drop(c.args.remove(i)),
            1 => *arg = word,
            2 => c.args.insert(i, word),
            3 => {
                let twice = arg.clone();
                c.args.insert(i, twice);
            }
            4 => c.args.swap(i, r.below(i + 1)),
            _ => {
                let b = mutate::mutate(r, std::mem::take(arg).into_bytes(), &[], &[]);
                *arg = String::from_utf8_lossy(&b).into_owned();
            }
        }
    }
    c.args.iter_mut().for_each(inside);
    Ok((c, (inputs, stdin)))
}

/// Changes an argument that could name a path outside the working directory,
/// and drops the NUL bytes no argument can hold.
fn inside(arg: &mut String) {
    *arg = arg.replace('\0', "");
    while arg.contains("..") {
        *arg = arg.replace("..", ".");
    }
    for start in ["/", "=/"] {
        while let Some(at) = arg.find(start).filter(|at| start == "=/" || *at == 0) {
            arg.remove(at + start.len() - 1);
        }
    }
}

/// Arguments that mean something to a command line, or nearly do.
const WORDS: &[&str] = &[
    "",
    "-",
    "--",
    "-o",
    "-h",
    "--help",
    "help",
    "--version",
    "--pretty",
    "--out",
    "--out=",
    "--limit",
    "--limit=-1",
    "99999999999999999999",
    "0",
    "=",
    "--=",
    "-=x",
    "--limit=1=2",
    "docx",
    "pptx",
    "xlsx",
    "vsdx",
    "read",
    "find",
    "apply",
    "create",
    "--empty",
    "ops",
    "\u{1F600}",
    "\n",
];

/// The format a case names, or has in the name of its document.
fn format(c: &Case) -> &str {
    c.id.split('/').next().unwrap_or("")
}

/// Puts the document of another case of the format in place of this one's,
/// so that every document meets every command.
fn swap(
    r: &mut Rng,
    c: &Case,
    cases: &[Case],
    store: &Store,
    inputs: &mut BTreeMap<String, Vec<u8>>,
) -> io::Result<()> {
    let zips: Vec<String> = inputs
        .iter()
        .filter(|(_, b)| b.starts_with(b"PK"))
        .map(|(n, _)| n.clone())
        .collect();
    let others: Vec<&Case> = cases.iter().filter(|o| format(o) == format(c)).collect();
    if zips.is_empty() || others.is_empty() {
        return Ok(());
    }
    for (_, h) in &r.pick(&others).inputs {
        let b = store.blob(h)?;
        if b.starts_with(b"PK") {
            inputs.insert(r.pick(&zips).clone(), b);
            break;
        }
    }
    Ok(())
}

/// Drops the hash that ties a plan to its document, which is not the same
/// any more.
pub fn unbind(b: &mut Vec<u8>) {
    let find = |b: &[u8], from: usize, what: &[u8]| {
        b[from..]
            .windows(what.len())
            .position(|w| w == what)
            .map(|i| from + i)
    };
    let Some(at) = find(b, 0, b"\"base\"") else {
        return;
    };
    let Some(end) = find(b, at, b",") else { return };
    b.drain(at..=end);
}

/// Mutates one input of the case: a package most often, and its plan or
/// other text now and then.
fn change(
    r: &mut Rng,
    c: &Case,
    inputs: &mut BTreeMap<String, Vec<u8>>,
    stdin: &mut Option<Vec<u8>>,
) {
    let is_zip = |b: &[u8]| b.starts_with(b"PK");
    let zips: Vec<String> = inputs
        .iter()
        .filter(|(_, b)| is_zip(b))
        .map(|(n, _)| n.clone())
        .collect();
    let texts: Vec<String> = inputs
        .iter()
        .filter(|(_, b)| !is_zip(b))
        .map(|(n, _)| n.clone())
        .collect();
    let text = !texts.is_empty() || stdin.is_some();
    if !zips.is_empty() && (!text || r.below(4) != 0) {
        let name = r.pick(&zips).clone();
        let b = inputs.remove(&name).unwrap_or_default();
        inputs.insert(name, package(r, b));
        return;
    }
    let json = c.args.iter().any(|a| a == "apply");
    let mut edit = |b: Vec<u8>| {
        if r.below(8) == 0 {
            return mutate::mutate(r, b, &[], if json { mutate::JSON } else { mutate::HTML });
        }
        let mut b = b;
        for _ in 0..1 + r.below(3) {
            b = if json {
                mutate::json_value(r, b)
            } else {
                mutate::markup(r, b)
            };
        }
        b
    };
    if let Some(b) = stdin.take_if(|_| texts.is_empty()) {
        *stdin = Some(edit(b));
    } else if let Some(name) = texts.first() {
        let b = inputs.remove(name).unwrap_or_default();
        inputs.insert(name.clone(), edit(b));
    }
}

/// Mutates a package: the content of one to three of its parts, mostly so
/// that it stays well formed, and now and then the list of its parts or the
/// archive itself.
fn package(r: &mut Rng, b: Vec<u8>) -> Vec<u8> {
    if r.below(16) == 0 {
        return mutate::mutate(r, b, &[], mutate::ZIP);
    }
    let b = Rc::new(b);
    let Ok(z) = Reader::new(b.clone()) else {
        return b.to_vec();
    };
    let mut parts: Vec<(Vec<u8>, Vec<u8>)> = z
        .file
        .iter()
        .map(|f| (f.header.name.clone(), f.read_all().unwrap_or_default()))
        .collect();
    if parts.is_empty() {
        return b.to_vec();
    }
    for _ in 0..1 + r.below(3) {
        let mut i = r.below(parts.len());
        for _ in 0..3 {
            // A package with damaged relationships gets no further.
            if parts[i].0.ends_with(b".rels") || parts[i].0.starts_with(b"[") {
                i = r.below(parts.len());
            }
        }
        match r.below(40) {
            0 if parts.len() > 1 => drop(parts.remove(i)),
            1 => {
                let p = parts[i].clone();
                parts.push(p);
            }
            2 => {
                let other = parts[r.below(parts.len())].1.clone();
                parts[i].1 = other;
            }
            3 => parts[i].0 = mutate::mutate(r, parts[i].0.clone(), &[], &[]),
            4 => parts[i].1 = mutate::mutate(r, std::mem::take(&mut parts[i].1), &[], mutate::XML),
            _ => {
                for _ in 0..1 + r.below(4) {
                    parts[i].1 = mutate::markup(r, std::mem::take(&mut parts[i].1));
                }
            }
        }
    }
    let mut w = Writer::new(Vec::new());
    for (name, body) in &parts {
        let h = FileHeader {
            name: name.clone(),
            method: gostd::zip::DEFLATE,
            ..Default::default()
        };
        if w.create_header(h).is_err() || w.write_all(body).is_err() {
            return b.to_vec();
        }
    }
    if w.close().is_err() {
        return b.to_vec();
    }
    w.into_inner()
}

/// Every file below `dir`.
fn files(dir: &Path) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d)? {
            let p = e?.path();
            if p.is_dir() {
                todo.push(p);
            } else {
                out.insert(
                    p.strip_prefix(dir)
                        .unwrap_or(&p)
                        .to_string_lossy()
                        .into_owned(),
                    std::fs::read(&p)?,
                );
            }
        }
    }
    Ok(out)
}

/// Runs a program over the inputs in `scratch`, which it empties first.
fn play(
    bin: &Path,
    c: &Case,
    inputs: &BTreeMap<String, Vec<u8>>,
    stdin: &Option<Vec<u8>>,
    scratch: &Path,
    deadline: Duration,
) -> io::Result<Outcome> {
    if scratch.exists() {
        std::fs::remove_dir_all(scratch)?;
    }
    let (work, tmp) = (scratch.join("work"), scratch.join("tmp"));
    std::fs::create_dir_all(&work)?;
    std::fs::create_dir_all(&tmp)?;
    for d in &c.dirs {
        std::fs::create_dir_all(work.join(d))?;
    }
    for (name, b) in inputs {
        std::fs::write(work.join(name), b)?;
    }
    let from = match stdin {
        Some(b) => {
            std::fs::write(scratch.join("stdin"), b)?;
            Stdio::from(std::fs::File::open(scratch.join("stdin"))?)
        }
        None => Stdio::null(),
    };
    let (out, err) = (scratch.join("stdout"), scratch.join("stderr"));
    let start = Instant::now();
    // The shell caps the memory of the program it becomes.
    let mut child = parity::command(Path::new("/bin/sh"), &tmp, false)
        .args([
            "-c",
            &format!("ulimit -v {MAX_MEMORY} 2>/dev/null; exec \"$0\" \"$@\""),
        ])
        .arg(bin)
        .args(&c.args)
        .current_dir(&work)
        .stdin(from)
        .stdout(std::fs::File::create(&out)?)
        .stderr(std::fs::File::create(&err)?)
        .spawn()?;
    let mut nap = Duration::from_micros(200);
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s.to_string();
        }
        if start.elapsed() > deadline {
            child.kill()?;
            child.wait()?;
            break TOO_LONG.to_string();
        }
        std::thread::sleep(nap);
        nap = (nap * 2).min(Duration::from_millis(5));
    };
    Ok(Outcome {
        status,
        stdout: std::fs::read(&out)?,
        stderr: std::fs::read(&err)?,
        files: files(&work)?,
    })
}

/// Has the program read a package it wrote; what went wrong, or None.
fn reopen(
    bin: &Path,
    c: &Case,
    b: &[u8],
    scratch: &Path,
    deadline: Duration,
) -> io::Result<Option<String>> {
    let mut read = c.clone();
    let name = format!("again.{}", format(c));
    read.args = vec![format(c).into(), "read".into(), name.clone()];
    let files = BTreeMap::from([(name, b.to_vec())]);
    let o = play(bin, &read, &files, &None, scratch, deadline)?;
    Ok((!o.ok()).then(|| format!("it cannot read its output: {}", reason(&o.stderr))))
}

/// The start of an error's message with its numbers left out, to count by.
fn reason(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let text = text
        .find("\"message\":")
        .map_or(&*text, |at| &text[at + 10..]);
    text.chars()
        .filter(|c| !c.is_ascii_digit())
        .take(110)
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// Writes a case's inputs and the answer into a directory.
fn save(
    dir: &Path,
    c: &Case,
    inputs: &BTreeMap<String, Vec<u8>>,
    stdin: &Option<Vec<u8>>,
    what: &str,
    o: &Outcome,
) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, b) in inputs {
        std::fs::write(dir.join(name), b)?;
    }
    if let Some(b) = stdin {
        std::fs::write(dir.join("stdin"), b)?;
    }
    std::fs::write(
        dir.join("cmd"),
        format!("{}\n# {}\n# {what}\n", c.command_line(), c.id),
    )?;
    std::fs::write(dir.join("stdout"), &o.stdout)?;
    std::fs::write(dir.join("stderr"), &o.stderr)?;
    for (f, b) in &o.files {
        if inputs.get(f) != Some(b) {
            std::fs::write(dir.join(format!("wrote.{}", f.replace('/', "_"))), b)?;
        }
    }
    Ok(())
}

/// An input of a case: its files by name, and its standard input.
pub type Inputs = (BTreeMap<String, Vec<u8>>, Option<Vec<u8>>);

/// A recorded case, one of its inputs changed: with `headers`, only the zip
/// headers of a package.
fn recorded(
    r: &mut Rng,
    cases: &[Case],
    store: &Store,
    headers: bool,
) -> io::Result<(Case, Inputs)> {
    let c = r.pick(cases);
    let mut inputs = BTreeMap::new();
    for (name, h) in &c.inputs {
        inputs.insert(name.clone(), store.blob(h)?);
    }
    let mut stdin = c.stdin.as_ref().map(|h| store.blob(h)).transpose()?;
    if c.args.iter().any(|a| a == "apply") {
        inputs
            .values_mut()
            .chain(&mut stdin)
            .filter(|b| !b.starts_with(b"PK"))
            .for_each(unbind);
    }
    // Under another document most plans find nothing and write nothing.
    if !headers && r.below(3) == 0 {
        swap(r, c, cases, store, &mut inputs)?;
    }
    if headers {
        let mut zips: Vec<&mut Vec<u8>> = inputs
            .values_mut()
            .filter(|b| b.starts_with(b"PK"))
            .collect();
        if !zips.is_empty() {
            let i = r.below(zips.len());
            *zips[i] = crate::headers::damage(r, std::mem::take(zips[i]));
        }
    } else {
        change(r, c, &mut inputs, &mut stdin);
    }
    Ok((c.clone(), (inputs, stdin)))
}

/// Runs the target on `--jobs` threads and returns the number of faults,
/// which it prints grouped by what they are.
pub fn run(o: &Options, bin: &Path, target: &str) -> io::Result<u64> {
    let bin = std::fs::canonicalize(bin)?;
    let deadline = Duration::from_secs(o.deadline.unwrap_or(DEADLINE));
    let store = Store {
        root: o
            .cases
            .clone()
            .unwrap_or_else(|| o.root.join("crates/parity/cases")),
    };
    let made_up = target == crate::XLSX_APPLY;
    let bad_text = target == crate::BAD_TEXT;
    let cmdline = target == crate::CMDLINE;
    let mut cases = if made_up {
        Vec::new()
    } else if cmdline {
        command_lines(&store, &o.filter)?
    } else {
        seeds(&store, &o.filter)?
    };
    if bad_text {
        cases.retain(crate::badtext::starts);
        if cases.is_empty() {
            return Err(io::Error::other("no recorded apply holds the filter"));
        }
    }
    let headers = target == crate::HEADERS;
    if headers {
        cases.retain(crate::badtext::starts);
        if cases.is_empty() {
            return Err(io::Error::other("no recorded apply holds the filter"));
        }
    }
    let (compared, written) = (AtomicU64::new(0), AtomicU64::new(0));
    let (next, errors) = (AtomicU64::new(o.from), AtomicU64::new(0));
    let found: Mutex<BTreeMap<String, (u64, u64)>> = Mutex::default();
    let reasons: Mutex<BTreeMap<String, u64>> = Mutex::default();
    let failed: Mutex<Option<io::Error>> = Mutex::default();
    let work = |scratch: PathBuf| -> io::Result<()> {
        loop {
            let n = next.fetch_add(1, Ordering::Relaxed);
            if n >= o.from + o.count {
                return if scratch.exists() {
                    std::fs::remove_dir_all(&scratch)
                } else {
                    Ok(())
                };
            }
            let mut r = Rng::new(o.seed, n);
            let (c, (inputs, stdin)) = if made_up {
                let (c, inputs) = crate::sheets::case(&mut r)?;
                (c, (inputs, None))
            } else if bad_text {
                crate::badtext::case(&mut r, &cases, &store)?
            } else if cmdline {
                arguments(&mut r, &cases, &store)?
            } else {
                recorded(&mut r, &cases, &store, headers)?
            };
            let (c, mut inputs) = (&c, inputs);
            if o.headers && r.below(4) > 0 {
                let zips = inputs.values_mut().filter(|b| b.starts_with(b"PK"));
                zips.for_each(|b| *b = mutate::zip_headers(&mut r, std::mem::take(b)));
            }
            if inputs.values().any(|b| b.len() > MAX_INPUT) {
                continue;
            }
            let done = play(&bin, c, &inputs, &stdin, &scratch, deadline)?;
            if !done.ok() {
                errors.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut reasons) = reasons.lock() {
                    *reasons.entry(reason(&done.stderr)).or_insert(0) += 1;
                }
            }
            let mut fault = done.crash().or_else(|| done.misanswers(&c.args));
            if fault.is_none() && !done.ok() && done.files != inputs {
                let start = if known(&done.stderr) { KNOWN } else { "" };
                fault = Some(format!("{start}a refused command changed a file"));
            }
            if bad_text && fault.is_none() {
                let mut n = 0;
                fault = crate::badtext::untouched(c, &inputs, &done.stdout, &done.files, &mut n);
                compared.fetch_add(n, Ordering::Relaxed);
            }
            if headers && fault.is_none() {
                for (name, b) in &done.files {
                    if !b.starts_with(b"PK") || inputs.get(name) == Some(b) {
                        continue;
                    }
                    written.fetch_add(1, Ordering::Relaxed);
                    let what = match crate::headers::lost(&inputs, b) {
                        Some(what) => Some(what),
                        None => reopen(&bin, c, b, &scratch, deadline)?,
                    };
                    fault = fault.or(what);
                }
            }
            let group = c.group().to_string();
            let Some(what) = fault.or_else(|| done.blames_itself()) else {
                continue;
            };
            let Ok(mut found) = found.lock() else {
                return Ok(());
            };
            let e = found.entry(format!("{what} [{group}]")).or_insert((0, n));
            e.0 += 1;
            if let Some(dir) = o.save.as_ref().filter(|_| e.0 <= o.show) {
                save(
                    &dir.join(format!("{target}-{}-{n}", o.seed)),
                    c,
                    &inputs,
                    &stdin,
                    &what,
                    &done,
                )?;
            }
        }
    };
    let base = std::env::temp_dir().join(format!("fuzz-{}", std::process::id()));
    std::thread::scope(|s| {
        for j in 0..o.jobs {
            let (scratch, work, failed) = (base.join(j.to_string()), &work, &failed);
            s.spawn(move || {
                if let (Err(e), Ok(mut f)) = (work(scratch), failed.lock()) {
                    *f = Some(e);
                }
            });
        }
    });
    if base.exists() {
        std::fs::remove_dir_all(&base)?;
    }
    if let Some(e) = failed.into_inner().ok().flatten() {
        return Err(e);
    }
    let found = found.into_inner().unwrap_or_default();
    for (what, (times, n)) in &found {
        println!("{target} {n} ({times} times): {what}");
    }
    let mut reasons: Vec<(String, u64)> = reasons
        .into_inner()
        .unwrap_or_default()
        .into_iter()
        .collect();
    reasons.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (what, n) in reasons.iter().take(if o.reasons { 40 } else { 0 }) {
        println!("{n:6} {what}");
    }
    let faults = found
        .iter()
        .filter(|(what, _)| !what.starts_with(KNOWN))
        .map(|(_, f)| f.0)
        .sum();
    println!(
        "{target}: {} cases from {} command lines, {} refused, {faults} faults",
        o.count,
        cases.len(),
        errors.into_inner()
    );
    if headers {
        println!(
            "{target}: {} packages it wrote were opened again",
            written.into_inner()
        );
    }
    if bad_text {
        println!(
            "{target}: {} parts it did not name were compared with the input",
            compared.into_inner()
        );
    }
    Ok(faults)
}
