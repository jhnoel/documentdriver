//! `parity --bin <path> --cases <dir>`: replays recorded cases, or records
//! them.

#![forbid(unsafe_code)]

use parity::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const USAGE: &str =
    "usage: parity --bin <path> --cases <dir> [--filter substr]... [--jobs N] [--limit N]
              [--shard i/n] [--show K] [--soffice] [--skip id]... [--failed file] [--list]
              [--single format]
       parity --cases <dir> --extract <case id> --to <dir>
       parity --bin <path> --cases <dir> --record [--files <dir>] [--stdin <file>] -- <argument>...
       parity --bin <path> --cases <dir> --update --filter substr [--filter substr]...

--filter   run the cases whose id, command line or op names hold the text (all given must match)
--limit    run at most N cases, spread evenly over the selection
--show     explain the first K failures (default 10)
--soffice  also run the cases that start LibreOffice
--skip     leave out the case with this id
--failed   write the failing case ids to this file
--list     print the selected cases instead of running them
--extract  write a case's inputs, streams and expected files into a directory
--single   the program is that of this format alone: run the cases that name it
--record   add the case of this command line; --files holds its input files
--update   run the selected cases, show what differs and record it as expected
";

#[derive(Default)]
struct Options {
    bin: Option<PathBuf>,
    cases: Option<PathBuf>,
    filter: Vec<String>,
    jobs: usize,
    limit: Option<usize>,
    shard: (usize, usize),
    show: usize,
    soffice: bool,
    single: Option<String>,
    skip: Vec<String>,
    failed: Option<PathBuf>,
    list: bool,
    extract: Option<String>,
    to: Option<PathBuf>,
    record: bool,
    update: bool,
    files: Option<PathBuf>,
    stdin: Option<PathBuf>,
    args: Vec<String>,
}

fn parse() -> Result<Options, String> {
    let mut o = Options {
        jobs: std::thread::available_parallelism().map_or(1, |n| n.get()),
        shard: (1, 1),
        show: 10,
        ..Options::default()
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{a} needs a value"));
        let number = |s: String| {
            s.parse::<usize>()
                .map_err(|_| format!("{s:?} is not a number"))
        };
        match a.as_str() {
            "--bin" => o.bin = Some(value()?.into()),
            "--cases" => o.cases = Some(value()?.into()),
            "--filter" => o.filter.push(value()?),
            "--jobs" => o.jobs = number(value()?)?.max(1),
            "--limit" => o.limit = Some(number(value()?)?),
            "--show" => o.show = number(value()?)?,
            "--shard" => {
                let v = value()?;
                let (i, n) = v.split_once('/').ok_or("--shard is i/n")?;
                o.shard = (number(i.into())?, number(n.into())?);
                if o.shard.0 < 1 || o.shard.0 > o.shard.1 {
                    return Err("--shard is i/n with 1 <= i <= n".into());
                }
            }
            "--soffice" => o.soffice = true,
            "--single" => o.single = Some(value()?),
            "--skip" => o.skip.push(value()?),
            "--failed" => o.failed = Some(value()?.into()),
            "--list" => o.list = true,
            "--extract" => o.extract = Some(value()?),
            "--to" => o.to = Some(value()?.into()),
            "--record" => o.record = true,
            "--update" => o.update = true,
            "--files" => o.files = Some(value()?.into()),
            "--stdin" => o.stdin = Some(value()?.into()),
            "--" => o.args.extend(args.by_ref()),
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    Ok(o)
}

/// Writes everything about one case into a directory.
fn extract(store: &Store, id: &str, to: &Path) -> Result<(), String> {
    let cases = store.load()?;
    let c = cases
        .iter()
        .find(|c| c.id == id || c.id.ends_with(&format!("/{id}")))
        .ok_or_else(|| format!("no case {id}"))?;
    let io = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(to.join("want")).map_err(io)?;
    store.stage(c, to).map_err(io)?;
    if let Some(h) = &c.stdin {
        std::fs::write(to.join("stdin"), store.blob(h).map_err(io)?).map_err(io)?;
    }
    for (name, h) in c
        .outputs
        .iter()
        .map(|(n, h)| (n.as_str(), h))
        .chain([("stdout", &c.stdout), ("stderr", &c.stderr)])
    {
        let path = to.join("want").join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(to)).map_err(io)?;
        match store.blob(h) {
            Ok(b) => std::fs::write(path, b).map_err(io)?,
            Err(_) => println!("{name}: only its hash is recorded: {h}"),
        }
    }
    println!(
        "cd {} && {}\nexit {}",
        to.display(),
        c.command_line(),
        c.exit
    );
    Ok(())
}

/// Adds the case of a command line, and shows what it recorded.
fn add(o: &Options, store: &Store, bin: &Path, scratch: &Path) -> Result<(), String> {
    if o.args.is_empty() {
        return Err("--record needs the command line after --".into());
    }
    let c = new_case(store, o.files.as_deref(), o.stdin.as_deref(), &o.args)?;
    let mut blobs: Vec<String> = c.inputs.iter().map(|(_, h)| h.clone()).collect();
    blobs.extend(c.stdin.clone());
    let done = if store.root.join(&c.id).exists() {
        Err(format!("the case {} is there; --update changes it", c.id))
    } else {
        record(bin, store, &c, scratch)
    };
    let c = match done {
        Ok(c) => c,
        Err(e) => {
            drop_unused(store, &blobs)?;
            return Err(e);
        }
    };
    let text = |h: &str| {
        let b = store.blob(h).map_err(|e| e.to_string())?;
        Ok::<_, String>(String::from_utf8_lossy(&b).into_owned())
    };
    println!("{}\n  $ {}\n  exit {}", c.id, c.command_line(), c.exit);
    println!(
        "stdout:\n{}\nstderr:\n{}",
        text(&c.stdout)?,
        text(&c.stderr)?
    );
    c.outputs
        .iter()
        .for_each(|(n, h)| println!("wrote {n} (sha256 {h})"));
    Ok(())
}

/// Records again the cases that differ, and shows how each did.
fn update(store: &Store, cases: &[Case], bin: &Path, scratch: &Path) -> Result<(), String> {
    let mut changed = 0;
    for c in cases {
        let diffs = run_case(bin, store, c, scratch).map_err(|e| e.to_string())?;
        if diffs.is_empty() {
            continue;
        }
        println!("{}\n  $ {}", c.id, c.command_line());
        diffs.iter().for_each(|d| println!("  {d}"));
        record(bin, store, c, scratch).map_err(|e| format!("{}: {e}", c.id))?;
        drop_unused(store, &[c.stdout.clone(), c.stderr.clone()])?;
        changed += 1;
    }
    println!("{changed} of {} cases recorded again", cases.len());
    Ok(())
}

/// The program under test.
fn binary(o: &Options) -> Result<PathBuf, String> {
    let bin = o.bin.as_ref();
    let bin = std::path::absolute(bin.ok_or_else(|| format!("--bin is required\n{USAGE}"))?)
        .map_err(|e| e.to_string())?;
    if !bin.is_file() {
        return Err(format!("{}: no such binary", bin.display()));
    }
    Ok(bin)
}

fn run() -> Result<bool, String> {
    let o = parse().map_err(|e| format!("{e}\n{USAGE}"))?;
    let root = o
        .cases
        .clone()
        .ok_or_else(|| format!("--cases is required\n{USAGE}"))?;
    let store = Store {
        root: std::path::absolute(root).map_err(|e| e.to_string())?,
    };
    if let Some(id) = &o.extract {
        return extract(&store, id, o.to.as_deref().ok_or("--extract needs --to")?).map(|()| true);
    }
    let scratch = std::env::temp_dir().join(format!("parity-{}", std::process::id()));
    let clean = || match scratch.exists() {
        true => std::fs::remove_dir_all(&scratch).map_err(|e| e.to_string()),
        false => Ok(()),
    };
    if o.record {
        let done = add(&o, &store, &binary(&o)?, &scratch);
        return clean().and(done).map(|()| true);
    }
    if o.update && o.filter.is_empty() {
        return Err("--update needs --filter: look at each case it changes".into());
    }
    if o.update && o.single.is_some() {
        return Err("--update records what the program of all formats does".into());
    }
    let mut cases = store.load()?;
    if let Some(f) = &o.single {
        cases = cases.iter().filter_map(|c| c.single(f)).collect();
    }
    cases.retain(|c| {
        let text = format!("{} {} {}", c.id, c.ops.join(" "), c.command_line());
        o.filter.iter().all(|f| text.contains(f.as_str()))
    });
    let mut i = 0;
    cases.retain(|_| {
        i += 1;
        (i - 1) % o.shard.1 == o.shard.0 - 1
    });
    if let Some(n) = o.limit
        && n < cases.len()
    {
        let total = cases.len();
        cases = (0..n).map(|k| cases[k * total / n].clone()).collect();
    }
    if o.list {
        cases
            .iter()
            .for_each(|c| println!("{}  [{}]  {}", c.id, c.ops.join(" "), c.command_line()));
        return Ok(true);
    }
    let bin = binary(&o)?;
    let all = cases.len();
    let soffice = o.soffice && find_soffice().is_some();
    cases.retain(|c| soffice || !c.soffice);
    if cases.len() < all {
        println!(
            "skipped {} LibreOffice cases ({})",
            all - cases.len(),
            if o.soffice {
                "it is not installed"
            } else {
                "no --soffice"
            }
        );
    }

    for id in &o.skip {
        let before = cases.len();
        cases.retain(|c| c.id != *id);
        println!(
            "{} {id}, as asked",
            if cases.len() < before {
                "skipped"
            } else {
                "not selected, so not skipped:"
            }
        );
    }

    if o.update {
        let done = update(&store, &cases, &bin, &scratch);
        return clean().and(done).map(|()| true);
    }

    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, Vec<String>)>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for w in 0..o.jobs.min(cases.len().max(1)) {
            let (next, results, cases, store, bin, dir) = (
                &next,
                &results,
                &cases,
                &store,
                &bin,
                scratch.join(w.to_string()),
            );
            s.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(c) = cases.get(i) else { return };
                    let diffs = run_case(bin, store, c, &dir)
                        .unwrap_or_else(|e| vec![format!("harness: {e}")]);
                    results
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .push((i, diffs));
                }
            });
        }
    });
    clean()?;
    let mut results = results.into_inner().unwrap_or_else(|p| p.into_inner());
    results.sort();

    let mut groups: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut failed = Vec::new();
    for (i, diffs) in &results {
        let c = &cases[*i];
        let mut names = vec![c.group().to_string()];
        let mut ops: Vec<_> = c
            .ops
            .iter()
            .filter(|o| !o.is_empty())
            .map(|o| format!("  {} {o}", c.group()))
            .collect();
        ops.sort();
        ops.dedup();
        names.extend(ops);
        for n in names {
            let e = groups.entry(n).or_default();
            e.1 += 1;
            e.0 += usize::from(diffs.is_empty());
        }
        if !diffs.is_empty() {
            failed.push(c.id.clone());
            if failed.len() <= o.show {
                println!("FAIL {}\n  $ {}", c.id, c.command_line());
                diffs.iter().for_each(|d| println!("  {d}"));
            }
        }
    }
    println!("{:<52} {:>7} {:>7}", "group", "pass", "total");
    for pass in [false, true] {
        // Commands first, then their operations.
        for (n, (ok, total)) in groups.iter().filter(|(n, _)| n.starts_with(' ') == pass) {
            println!(
                "{n:<52} {ok:>7} {total:>7}{}",
                if ok < total { "  <" } else { "" }
            );
        }
    }
    println!(
        "{} of {} cases pass",
        results.len() - failed.len(),
        results.len()
    );
    if let Some(p) = &o.failed {
        std::fs::write(
            p,
            failed.iter().map(|f| format!("{f}\n")).collect::<String>(),
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(failed.is_empty())
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("parity: {e}");
            ExitCode::from(2)
        }
    }
}
