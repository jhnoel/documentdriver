//! Recording cases from a program: a new command line, or cases that are
//! there and whose results changed.

use crate::*;
use std::fs;
use std::path::Path;

/// Runs a case twice and stores what it did as what it must do. Nothing is
/// written when it takes too long, ends by a signal or does not repeat.
/// Standard error and output are kept whole; of a file it writes, the hash.
pub fn record(bin: &Path, store: &Store, c: &Case, scratch: &Path) -> Result<Case, String> {
    let io = |e: std::io::Error| e.to_string();
    let run = || play(bin, store, c, scratch).map_err(io);
    let p = run()?.ok_or("it takes too long")?;
    let mut new = c.clone();
    new.exit = p.exit.ok_or("a signal ended it")?;
    new.stdout = sha256_hex(&p.stdout);
    new.stderr = sha256_hex(&p.stderr);
    new.outputs = Vec::new();
    for (name, b) in &p.files {
        let h = sha256_hex(b);
        if !c.inputs.iter().any(|(n, was)| n == name && *was == h) {
            new.outputs.push((name.clone(), h));
        }
    }
    // Zip headers hold the time in steps of two seconds.
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let again = run()?.ok_or("it takes too long")?;
    if again.exit != p.exit
        || again.stdout != p.stdout
        || again.stderr != p.stderr
        || again.files != p.files
    {
        return Err(
            "two runs differ: give an apply or create that makes ids or dates --clock".into(),
        );
    }
    store.put(&p.stdout).map_err(io)?;
    store.put(&p.stderr).map_err(io)?;
    store.save(&new).map_err(io)?;
    Ok(new)
}

/// A new case: the command line `args` over the files of `dir` (its empty
/// directories too), and `stdin`. Its id comes from all of them.
pub fn new_case(
    store: &Store,
    dir: Option<&Path>,
    stdin: Option<&Path>,
    args: &[String],
) -> Result<Case, String> {
    let read = |p: &Path| fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    let mut c = Case {
        args: args.to_vec(),
        ..Case::default()
    };
    let mut plans = Vec::new();
    if let Some(dir) = dir {
        for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = e.map_err(|e| e.to_string())?.path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| format!("{}: its name is not text", path.display()))?
                .to_string();
            if path.is_dir() {
                c.dirs.push(name);
                continue;
            }
            let b = read(&path)?;
            c.inputs
                .push((name, store.put(&b).map_err(|e| e.to_string())?));
            plans.push(b);
        }
    }
    if let Some(p) = stdin {
        let b = read(p)?;
        c.stdin = Some(store.put(&b).map_err(|e| e.to_string())?);
        plans.push(b);
    }
    c.inputs.sort();
    c.dirs.sort();
    plans.iter().for_each(|b| c.ops.extend(op_names(b)));
    let words: Vec<&str> = args
        .iter()
        .take(2)
        .map(String::as_str)
        .filter(|a| !a.is_empty() && a.bytes().all(|b| b.is_ascii_lowercase()))
        .collect();
    let group = match words[..] {
        [format, command] => format!("{format}/{command}"),
        _ => "program/other".to_string(),
    };
    c.id = format!("{group}/{}", &sha256_hex(c.input_text().as_bytes())[..12]);
    Ok(c)
}

/// The operations a plan names in its "op" members, each once: words with a
/// dot, so that a text does not pass for one. Only results are counted by
/// them.
fn op_names(plan: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(plan);
    let mut out: Vec<String> = Vec::new();
    if !text.trim_start().starts_with(['{', '[']) {
        return out;
    }
    for rest in text.split("\"op\"").skip(1) {
        let name = rest
            .trim_start()
            .strip_prefix(':')
            .and_then(|r| r.trim_start().strip_prefix('"'))
            .and_then(|r| r.split('"').next())
            .unwrap_or("");
        let plain = |b: u8| b.is_ascii_lowercase() || b == b'_' || b == b'.';
        if name.contains('.') && name.bytes().all(plain) && !out.iter().any(|o| o == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// Deletes those of the blobs that no case names any more.
pub fn drop_unused(store: &Store, blobs: &[String]) -> Result<(), String> {
    let cases = store.load()?;
    let used = |h: &str| {
        cases.iter().any(|c| {
            c.stdout == h
                || c.stderr == h
                || c.stdin.as_deref() == Some(h)
                || c.inputs.iter().chain(&c.outputs).any(|(_, x)| x == h)
        })
    };
    for h in blobs {
        let path = store.blob_path(h);
        if path.exists() && !used(h) {
            fs::remove_file(path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
