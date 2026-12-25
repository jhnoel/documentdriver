//! The programs of one format, named after it (feature single). Each replays
//! the recorded cases of its format too: tools/rust-check.sh, step single.
#![cfg(feature = "single")]
#![forbid(unsafe_code)]

use std::process::{Command, Output};

/// The one format of this program.
const FORMAT: &str = if cfg!(feature = "docx") {
    "docx"
} else if cfg!(feature = "pptx") {
    "pptx"
} else if cfg!(feature = "xlsx") {
    "xlsx"
} else {
    "vsdx"
};

/// Runs the program.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_documentdriver"))
        .args(args)
        .output()
        .expect("the program starts")
}

/// What a command line that succeeds prints.
fn printed(args: &[&str]) -> String {
    let out = run(args);
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).expect("text")
}

/// --version names the program and its one format.
#[test]
fn says_what_it_is() {
    let want =
        format!("{{\"tool\":\"{FORMAT}\",\"version\":\"0.0.0\",\"formats\":[\"{FORMAT}\"]}}\n");
    for args in [&["--version"][..], &[FORMAT, "--version"]] {
        assert_eq!(printed(args), want);
    }
}

/// The format's name may lead, so a caller can swap the program for the one
/// of all formats; either way help shows the short command lines.
#[test]
fn format_name_may_lead() {
    for rest in [
        &["help"][..],
        &["--help"],
        &["help", "ops"],
        &["help", "read"],
    ] {
        let short = printed(rest);
        assert_eq!(printed(&[&[FORMAT], rest].concat()), short);
        assert!(!short.contains("documentdriver"), "{rest:?}: {short}");
    }
    assert!(printed(&["help"]).contains(&format!("usage: {FORMAT} <command>")));
}

/// Another format's name is no command of it.
#[test]
fn refuses_another_format() {
    let other = if FORMAT == "docx" { "xlsx" } else { "docx" };
    let out = run(&[other, "read", "in"]);
    assert_eq!(out.status.code(), Some(2));
    let said = String::from_utf8(out.stderr).expect("text");
    assert!(
        said.contains(&format!("{FORMAT} has no command {other}"))
            && said.contains(&format!("run `{FORMAT} help`")),
        "{said}"
    );
}
