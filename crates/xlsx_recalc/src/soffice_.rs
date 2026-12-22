use crate::*;
use gostd::errors::path_error;
use gostd::path::filepath;
use gostd::{Error, Result, errorf};
use std::fs;
use std::io::Write;

/// The profile's settings: recalculate always on loading a workbook.
const REGISTRY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry"><item oor:path="/org.openoffice.Office.Calc/Formula/Load"><prop oor:name="OOXMLRecalcMode" oor:op="fuse"><value>0</value></prop></item></oor:items>"#;

/// Compute runs LibreOffice on a copy of xlsx (a sealed workbook) and
/// returns its formula values (chunk G17), as the package doc says. The
/// process runs with a fresh private profile in a temporary directory
/// that is removed afterwards, with no network access asked for and no
/// GUI (--headless --norestore --nologo --nodefault --nolockcheck).
///
/// It is unavailable on wasip1: there are no processes.
pub fn compute(xlsx: &[u8], opt: &Options) -> Result<Vec<Value>> {
    if cfg!(target_os = "wasi") {
        return Err(err_unavailable());
    }
    let mut name = opt.soffice.clone();
    if name.is_empty() {
        name = gostd::os::text(&std::env::var_os("DD_SOFFICE").unwrap_or_default());
    }
    let bin = if name.is_empty() {
        name = "soffice".into();
        soffice::find("", &name, soffice::DEFAULT_PATHS)
    } else {
        soffice::find("", &name, &[])
    };
    if bin.is_empty() {
        let e = err_unavailable();
        return Err(errorf!(wrap e; "{e}: {name}"));
    }
    let dir = mkdir_temp("xlsx-recalc-")
        .map_err(|e| errorf!(wrap e; "recalc: create temporary directory: {e}"))?;
    let values = convert(xlsx, opt, &bin, &dir);
    match fs::remove_dir_all(gostd::os::path(&dir)) {
        Ok(()) => values,
        Err(e) => Err(errors_join_cleanup(
            values.err().as_ref(),
            &path_error("unlinkat", &dir, e),
        )),
    }
}

/// convert is Compute's work in the temporary directory dir.
fn convert(xlsx: &[u8], opt: &Options, bin: &str, dir: &str) -> Result<Vec<Value>> {
    let profile = filepath::join(&[dir, "profile"]);
    let user = filepath::join(&[&profile, "user"]);
    for path in [&profile, &user] {
        mkdir(path).map_err(|e| errorf!(wrap e; "recalc: create profile: {e}"))?;
    }
    write_file(
        &filepath::join(&[&user, "registrymodifications.xcu"]),
        REGISTRY.as_bytes(),
    )
    .map_err(|e| errorf!(wrap e; "recalc: write profile: {e}"))?;
    let input_dir = filepath::join(&[dir, "input"]);
    let output_dir = filepath::join(&[dir, "output"]);
    for path in [&input_dir, &output_dir] {
        mkdir(path).map_err(|e| errorf!(wrap e; "recalc: create conversion directory: {e}"))?;
    }
    let input = filepath::join(&[&input_dir, "workbook.xlsx"]);
    write_file(&input, xlsx).map_err(|e| errorf!(wrap e; "recalc: write workbook: {e}"))?;
    let timeout = if opt.timeout == 0 {
        2 * gostd::time::MINUTE
    } else {
        opt.timeout
    };
    let profile_url = gostd::url::URL {
        scheme: "file".into(),
        path: filepath::to_slash(&profile),
        ..Default::default()
    }
    .to_string();
    let installation = format!("-env:UserInstallation={profile_url}");
    // soffice.Run kills the process group on timeout and after the exit,
    // so LibreOffice's soffice.bin child never outlives the call.
    let args = [
        &installation,
        "--headless",
        "--norestore",
        "--nologo",
        "--nodefault",
        "--nolockcheck",
        "--convert-to",
        "xlsx",
        "--outdir",
        &output_dir,
        &input,
    ];
    if let (_, Err(e)) = soffice::run(timeout, "", bin, &args) {
        return Err(errorf!(wrap e; "recalc: conversion: {e}"));
    }
    let output = filepath::join(&[&output_dir, "workbook.xlsx"]);
    let converted = fs::read(gostd::os::path(&output))
        .map_err(|e| path_error("open", &output, e))
        .map_err(|e| errorf!(wrap e; "recalc: read converted workbook: {e}"))?;
    values(&converted)
}

/// mkdir_temp makes a new private directory named prefix and a random
/// suffix in the system's temporary directory.
fn mkdir_temp(prefix: &str) -> Result<String> {
    let mut n = [0; 8];
    gostd::rand::fill(&mut n)?;
    let name = format!("{prefix}{}", u64::from_le_bytes(n));
    let dir = filepath::join(&[&gostd::os::temp_dir(), &name]);
    mkdir(&dir)?;
    Ok(dir)
}

/// mkdir makes a directory only its owner can use.
fn mkdir(path: &str) -> Result<()> {
    #[cfg_attr(not(unix), allow(unused_mut))] // only Unix has a mode to set
    let mut b = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(gostd::os::path(path))
        .map_err(|e| path_error("mkdir", path, e))
}

/// write_file writes a new file only its owner can read.
fn write_file(path: &str, data: &[u8]) -> Result<()> {
    let mut o = fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(gostd::os::path(path))
        .map_err(|e| path_error("open", path, e))?
        .write_all(data)
        .map_err(|e| path_error("write", path, e))
}

/// errorsJoinCleanup returns err joined with a temporary-directory cleanup failure.
pub(crate) fn errors_join_cleanup(err: Option<&Error>, cleanup: &Error) -> Error {
    match err {
        None => errorf!(wrap cleanup; "recalc: remove temporary directory: {cleanup}"),
        Some(err) => {
            errorf!(wrap err, cleanup; "{err}; recalc: remove temporary directory: {cleanup}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// E9: a stale cached value is recomputed (OOXMLRecalcMode=0). Only when
    /// DD_SOFFICE names the binary.
    #[test]
    fn compute_recalculates() {
        let Ok(bin) = std::env::var("DD_SOFFICE") else {
            return;
        };
        let rows = r#"<row r="1"><c r="A1"><v>7</v></c></row><row r="2"><c r="A2"><v>3</v></c></row><row r="3"><c r="A3"><f>A1+A2</f><v>5</v></c></row>"#;
        let data =
            crate::values::tests::book(&[("A", rows)], &[], r#"<calcPr fullCalcOnLoad="1"/>"#);
        let got = compute(
            &data,
            &Options {
                soffice: bin,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(got.iter().map(|v| v.v.as_str()).collect::<Vec<_>>(), ["10"]);
    }

    #[test]
    fn compute_unavailable() {
        let opt = Options {
            soffice: "/nonexistent/soffice".into(),
            ..Options::default()
        };
        let err = compute(b"", &opt).unwrap_err();
        assert!(err.is(&err_unavailable()), "{err}");
    }

    #[test]
    fn cleanup_failure_joins() {
        let (first, cleanup) = (gostd::errors::new("first"), gostd::errors::new("busy"));
        let alone = errors_join_cleanup(None, &cleanup);
        assert_eq!(
            alone.to_string(),
            "recalc: remove temporary directory: busy"
        );
        let both = errors_join_cleanup(Some(&first), &cleanup);
        assert_eq!(
            both.to_string(),
            "first; recalc: remove temporary directory: busy"
        );
        assert!(both.is(&first) && both.is(&cleanup));
    }

    #[cfg(unix)]
    #[test]
    fn compute_failures() {
        let dir = mkdir_temp("recalc-test-").unwrap();
        for (name, script, timeout, late) in [
            ("exit", "exit 3", gostd::time::SECOND, false),
            ("no-output", "exit 0", gostd::time::SECOND, false),
            ("timeout", "exec sleep 10", gostd::time::SECOND / 20, true),
        ] {
            let bin = filepath::join(&[&dir, name]);
            write_file(&bin, format!("#!/bin/sh\n{script}\n").as_bytes()).unwrap();
            fs::set_permissions(&bin, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
            let start = std::time::Instant::now();
            assert!(
                compute(
                    b"",
                    &Options {
                        soffice: bin,
                        timeout
                    }
                )
                .is_err(),
                "{name}"
            );
            assert!(
                !late || start.elapsed().as_secs() < 8,
                "{name}: the program was not killed"
            );
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
