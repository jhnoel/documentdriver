//! The harness finds what a parser can do wrong, and goes on after it.
#![forbid(unsafe_code)]

use std::process::Command;

/// A panic, an abort, a hang and, where the system caps memory, a parser
/// that takes all of it are one fault each; the cases around them run.
#[test]
fn every_kind_of_fault_is_found() {
    let count = if cfg!(target_os = "linux") { 6 } else { 4 };
    let out = Command::new(env!("CARGO_BIN_EXE_fuzz"))
        .args(["--deadline", "3", "--show", "9", "--jobs", "1", "--count"])
        .args([&count.to_string(), "faulty"])
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert_eq!(lines[0], "faulty 1: panic: a panic");
    assert!(
        lines[1].starts_with("faulty 2: the process ended: signal"),
        "{text}"
    );
    assert_eq!(lines[2], "faulty 3: no end after 3 s");
    if count == 6 {
        assert!(
            lines[3].starts_with("faulty 4: the process ended: signal"),
            "{text}"
        );
    }
    let faults = count.min(5) - 1;
    assert_eq!(
        lines[lines.len() - 1],
        format!("faulty: {count} cases, 0 refused, {faults} faults")
    );
}
