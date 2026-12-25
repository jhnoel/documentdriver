//! Runs the programs of a release that are for this machine.
use crate::Result;
use crate::files::{self, FORMATS, TOOL};
use gostd::json;
use std::path::Path;
use std::process::Command;

/// What `path` prints when it is called with `args`.
fn output(path: &Path, args: &[&str]) -> Result<String> {
    let failed = |e: String| format!("{} {}: {e}", path.display(), args.join(" "));
    let out = Command::new(path)
        .args(args)
        .output()
        .map_err(|e| failed(e.to_string()))?;
    if !out.status.success() {
        return Err(failed(out.status.to_string()));
    }
    String::from_utf8(out.stdout).map_err(|e| failed(e.to_string()))
}

/// Runs `path` with --version and checks that it names the program `tool`,
/// the version and `formats`, all of them.
fn says(path: &Path, tool: &str, version: &str, formats: &[&str]) -> Result<()> {
    let printed = output(path, &["--version"])?;
    let is = |v: Option<&json::Value>, want: &str| v.and_then(json::Value::as_str) == Some(want);
    let right = json::parse(printed.as_bytes()).is_ok_and(|v| {
        is(v.get("tool"), tool)
            && is(v.get("version"), version)
            && v.get("formats")
                .and_then(json::Value::as_array)
                .is_some_and(|got| {
                    got.len() == formats.len()
                        && got.iter().zip(formats).all(|(f, want)| is(Some(f), want))
                })
    });
    if right {
        return Ok(());
    }
    Err(format!(
        "{} --version = {}, want tool {tool} version {version} formats {formats:?}",
        path.display(),
        printed.trim()
    ))
}

/// Checks what the program of one format says it is, and its help.
pub fn single(path: &Path, format: &str, version: &str) -> Result<()> {
    says(path, format, version, &[format])?;
    let help = output(path, &["help"])?;
    if !help.contains(&format!("usage: {format} <command>")) {
        return Err(format!("{} help printed {help:?}", path.display()));
    }
    Ok(())
}

/// Checks what the program of all formats says it is, and each format's help.
pub fn program(path: &Path, version: &str) -> Result<()> {
    says(path, TOOL, version, &FORMATS)?;
    for f in FORMATS {
        let help = output(path, &[f, "help"])?;
        if !help.contains(&format!("usage: {TOOL} {f} ")) {
            return Err(format!("{} {f} help printed {help:?}", path.display()));
        }
    }
    Ok(())
}

/// Runs the program of a verified wheel from a directory of its own.
pub fn packed(program_bytes: &[u8], version: &str) -> Result<()> {
    let dir = gostd::os::mkdir_temp("wheel-bin-").map_err(|e| format!("unpack the wheel: {e}"))?;
    let path = Path::new(dir.path()).join(TOOL);
    files::write(&path, program_bytes, true)?;
    program(&path, version)
}
