//! The whole-program targets: a recorded command line (`crates/parity`) with
//! one of its inputs mutated, or a made-up case (`sheets`), run by both
//! programs in the same directory.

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

/// How long either program may take over a case.
const TIMEOUT: Duration = Duration::from_secs(20);

/// An answer that takes this long, and ten times the other's, is reported.
const SLOW: Duration = Duration::from_secs(1);

/// The address space either program may use, in KiB.
const MAX_MEMORY: u64 = 4 << 20;

/// The largest package written into a scratch directory.
const MAX_INPUT: usize = 8 << 20;

/// What a run left behind.
struct Outcome {
    status: String,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
    took: Duration,
}

impl Outcome {
    /// Where the program crashed: the reason and the first line of its own code.
    fn crash(&self) -> Option<String> {
        let text = String::from_utf8_lossy(&self.stderr);
        if self.status == "timeout" || self.status.contains("signal") {
            return Some(self.status.clone());
        }
        if let Some(at) = text.find("panicked at ") {
            return Some(
                text[at + 12..]
                    .lines()
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
        let at = text
            .find("panic: ")
            .or_else(|| text.find("fatal error: "))
            .filter(|_| text.contains("goroutine "))?;
        let place = text[at..]
            .lines()
            .find(|l| l.starts_with('\t') && l.contains("/internal/"))
            .unwrap_or("");
        Some(format!(
            "{} {}",
            text[at..].lines().next().unwrap_or(""),
            place.rsplit("/internal/").next().unwrap_or("")
        ))
    }
}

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
        .args(["-c", &format!("ulimit -v {MAX_MEMORY}; exec \"$0\" \"$@\"")])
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
        if start.elapsed() > TIMEOUT {
            child.kill()?;
            child.wait()?;
            break "timeout".to_string();
        }
        std::thread::sleep(nap);
        nap = (nap * 2).min(Duration::from_millis(5));
    };
    let took = start.elapsed();
    Ok(Outcome {
        status,
        stdout: std::fs::read(&out)?,
        stderr: std::fs::read(&err)?,
        files: files(&work)?,
        took,
    })
}

/// What differs between two outcomes: a short name to count it under, and
/// an explanation.
fn compare(go: &Outcome, rust: &Outcome) -> Option<(String, String)> {
    if let Some(at) = rust.crash() {
        let also = go
            .crash()
            .map_or(String::new(), |g| format!(" (Go too: {g})"));
        return Some((format!("RUST CRASH {at}{also}"), String::new()));
    }
    if let Some(at) = go.crash() {
        return Some((format!("GO CRASH {at}"), String::new()));
    }
    let text = |g: &[u8], r: &[u8]| crate::explain(g, r);
    if go.status != rust.status {
        return Some((
            format!("exit: go {}, rust {}", go.status, rust.status),
            format!(
                "{}\n{}",
                text(&go.stdout, &rust.stdout),
                text(&go.stderr, &rust.stderr)
            ),
        ));
    }
    if go.stdout != rust.stdout {
        return Some(("stdout".into(), text(&go.stdout, &rust.stdout)));
    }
    if go.stderr != rust.stderr {
        return Some(("stderr".into(), text(&go.stderr, &rust.stderr)));
    }
    if go.files != rust.files {
        let names: Vec<&String> = go
            .files
            .keys()
            .chain(rust.files.keys())
            .filter(|n| go.files.get(*n) != rust.files.get(*n))
            .collect();
        return Some((format!("files {}", names[0]), String::new()));
    }
    let (a, b) = (go.took, rust.took);
    (a.max(b) > SLOW && a.max(b) > 10 * a.min(b))
        .then(|| (format!("slow: go {a:?}, rust {b:?}"), String::new()))
}

/// Whether the port refuses at the save a member whose data the archive does
/// not hold whole, writing nothing, while Go copies it: Go succeeds, or
/// fails to open its own copy.
fn refuses_cut_member(inputs: &BTreeMap<String, Vec<u8>>, go: &Outcome, rust: &Outcome) -> bool {
    let error = String::from_utf8_lossy(&rust.stderr);
    let go_copies = go.status.ends_with(": 0")
        || String::from_utf8_lossy(&go.stderr).contains("share compressed data");
    if !go_copies || rust.files != *inputs || !error.contains("\"code\":\"invalid_document\"") {
        return false;
    }
    inputs.values().filter(|b| b.starts_with(b"PK")).any(|b| {
        let Ok(z) = Reader::new(Rc::new(b.clone())) else {
            return false;
        };
        z.file.iter().any(|f| {
            f.raw().is_ok_and(|raw| !raw.is_whole())
                && error.contains(&format!(
                    "{} cannot be read: its zip member is damaged",
                    f.header.name_str().trim_start_matches('/')
                ))
        })
    })
}

/// Has the port read a package it wrote; what went wrong, or None.
fn reopen(bin: &Path, c: &Case, b: &[u8], scratch: &Path) -> io::Result<Option<String>> {
    let mut read = c.clone();
    let name = format!("again.{}", format(c));
    read.args = vec![format(c).into(), "read".into(), name.clone()];
    let files = BTreeMap::from([(name, b.to_vec())]);
    let o = play(bin, &read, &files, &None, scratch)?;
    Ok((!o.status.ends_with(": 0"))
        .then(|| format!("the port cannot read its output: {}", reason(&o.stderr))))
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
        .collect()
}

/// Writes a case's inputs and both answers into a directory.
fn save(
    dir: &Path,
    c: &Case,
    inputs: &BTreeMap<String, Vec<u8>>,
    stdin: &Option<Vec<u8>>,
    what: &str,
    go: &Outcome,
    rust: &Outcome,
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
    for (name, o) in [("go", go), ("rust", rust)] {
        std::fs::write(dir.join(format!("{name}.out")), &o.stdout)?;
        std::fs::write(dir.join(format!("{name}.err")), &o.stderr)?;
        for (f, b) in &o.files {
            if inputs.get(f) != Some(b) {
                std::fs::write(dir.join(format!("{name}.file.{}", f.replace('/', "_"))), b)?;
            }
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

/// Runs the target on `--jobs` threads and returns the number of
/// differences, which it prints grouped by what differs.
pub fn run(o: &Options, target: &str) -> io::Result<u64> {
    let Some((go_bin, rust_bin)) = o.go_program.as_ref().zip(o.program.as_ref()) else {
        return Err(io::Error::other(
            "the target needs --go-program and --program",
        ));
    };
    let (go_bin, rust_bin) = (
        std::fs::canonicalize(go_bin)?,
        std::fs::canonicalize(rust_bin)?,
    );
    let store = Store {
        root: o
            .cases
            .clone()
            .unwrap_or_else(|| o.root.join("crates/parity/cases")),
    };
    let made_up = target == crate::XLSX_APPLY;
    let bad_text = target == crate::BAD_TEXT;
    let mut cases = if made_up {
        Vec::new()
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
    let refused = AtomicU64::new(0);
    let (next, errors) = (AtomicU64::new(o.from), AtomicU64::new(0));
    let found: Mutex<BTreeMap<String, (u64, u64, String)>> = Mutex::default();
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
            let go = play(&go_bin, c, &inputs, &stdin, &scratch)?;
            let rust = play(&rust_bin, c, &inputs, &stdin, &scratch)?;
            if !go.status.ends_with(": 0") {
                errors.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut reasons) = reasons.lock() {
                    *reasons.entry(reason(&go.stderr)).or_insert(0) += 1;
                }
            }
            let mut differs = compare(&go, &rust);
            if bad_text {
                let mut n = 0;
                if let Some(what) =
                    crate::badtext::untouched(c, &inputs, &rust.stdout, &rust.files, &mut n)
                {
                    differs = Some((what, String::new()));
                }
                compared.fetch_add(n, Ordering::Relaxed);
            }
            if differs.is_some() && refuses_cut_member(&inputs, &go, &rust) {
                refused.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            if headers && go.status != rust.status {
                // Apart by the port's reason, for a refusal only it makes.
                if let Some((what, _)) = &mut differs {
                    *what = format!("{what}: {}", reason(&rust.stderr));
                }
            }
            if headers && !rust.status.ends_with(": 0") && rust.files != inputs {
                differs = Some(("a refused apply changed a file".into(), String::new()));
            }
            if headers && differs.is_none() {
                for (name, b) in &rust.files {
                    if !b.starts_with(b"PK") || inputs.get(name) == Some(b) {
                        continue;
                    }
                    written.fetch_add(1, Ordering::Relaxed);
                    let what = match crate::headers::lost(&inputs, b) {
                        Some(what) => Some(what),
                        None => reopen(&rust_bin, c, b, &scratch)?,
                    };
                    differs = differs.or(what.map(|w| (w, String::new())));
                }
            }
            let Some((what, why)) = differs else { continue };
            // A plan that changes many places is expected to take Go longer.
            if made_up
                && go.took > rust.took
                && (what.starts_with("slow") || what == "GO CRASH timeout")
            {
                continue;
            }
            let group = c.group().to_string();
            let Ok(mut found) = found.lock() else {
                return Ok(());
            };
            let e = found
                .entry(format!("{what} [{group}]"))
                .or_insert((0, n, why));
            e.0 += 1;
            if let Some(dir) = o.save.as_ref().filter(|_| e.0 <= o.show) {
                save(
                    &dir.join(format!("{target}-{}-{n}", o.seed)),
                    c,
                    &inputs,
                    &stdin,
                    &what,
                    &go,
                    &rust,
                )?;
            }
        }
    };
    let base = std::env::temp_dir().join(format!("difffuzz-{}", std::process::id()));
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
    for (what, (times, n, why)) in &found {
        println!("{target} {n} ({times} times): {what}\n{why}");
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
    let differ = found.values().map(|f| f.0).sum();
    println!(
        "{target}: {} cases from {} command lines, {} fail, {differ} differ",
        o.count,
        cases.len(),
        errors.into_inner()
    );
    let refused = refused.into_inner();
    if refused > 0 {
        println!(
            "{target}: {refused} more where only the port refuses a member whose data is cut off"
        );
    }
    if headers {
        println!(
            "{target}: {} packages the port wrote were opened again",
            written.into_inner()
        );
    }
    if bad_text {
        println!(
            "{target}: {} parts the port did not name were compared with the input",
            compared.into_inner()
        );
    }
    Ok(differ)
}
