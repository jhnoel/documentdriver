//! Replays the committed cases against the built `documentdriver`.

use parity::*;
use std::path::{Path, PathBuf};

/// The binary under test: `PARITY_BIN`, else `documentdriver` beside this
/// test's own target directory.
fn binary() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("PARITY_BIN") {
        return Some(p.into());
    }
    let profile = Path::new(env!("CARGO_BIN_EXE_parity")).parent()?;
    let p = profile.join(format!("documentdriver{}", std::env::consts::EXE_SUFFIX));
    p.is_file().then_some(p)
}

#[test]
fn committed_cases() {
    let Some(bin) = binary() else {
        eprintln!(
            "skipped: documentdriver is not built (cargo build -p documentdriver, or set PARITY_BIN)"
        );
        return;
    };
    let store = Store {
        root: Path::new(env!("CARGO_MANIFEST_DIR")).join("cases"),
    };
    let cases = store.load().unwrap();
    assert!(!cases.is_empty());
    let scratch =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("parity-{}", std::process::id()));
    let mut failed = Vec::new();
    for c in cases.iter().filter(|c| !c.soffice) {
        let diffs = run_case(&bin, &store, c, &scratch).unwrap();
        if !diffs.is_empty() {
            failed.push(format!(
                "{}\n  $ {}\n  {}",
                c.id,
                c.command_line(),
                diffs.join("\n  ")
            ));
        }
    }
    std::fs::remove_dir_all(&scratch).unwrap();
    assert!(
        failed.is_empty(),
        "{} of {} cases fail:\n{}",
        failed.len(),
        cases.len(),
        failed[..failed.len().min(10)].join("\n")
    );
}
