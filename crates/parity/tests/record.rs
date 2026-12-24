//! The case format and the recorder, on the committed cases and on a
//! program made up here.

use parity::*;
use std::path::Path;

/// The text of every committed case has the lines its parse writes; those
/// written by hand have some in another order.
#[test]
fn case_text_round_trips() {
    let store = Store {
        root: Path::new(env!("CARGO_MANIFEST_DIR")).join("cases"),
    };
    for c in store.load().unwrap() {
        let text = std::fs::read_to_string(store.root.join(&c.id).join("case")).unwrap();
        let sorted = |s: &str| {
            let mut lines: Vec<String> = s.lines().map(String::from).collect();
            lines.sort();
            lines
        };
        assert_eq!(sorted(&c.text()), sorted(&text), "{}", c.id);
    }
}

/// An empty argument is the word `arg` alone, with or without the space
/// after it, and no line ends in white space whatever a value ends in.
#[test]
fn no_line_ends_in_white_space() {
    for text in [
        "arg read\narg\narg x\nexit 0\n",
        "arg read\narg \narg x\nexit 0\n",
    ] {
        assert_eq!(Case::parse("a", text).unwrap().args, ["read", "", "x"]);
    }
    let args = ["", " ", "a  ", "a\t", "\\s", "\\", " a", "\u{a0}"].map(String::from);
    let c = Case {
        args: args.to_vec(),
        inputs: vec![("in ".into(), "0".into())],
        dirs: vec!["d ".into()],
        ..Case::default()
    };
    let text = c.input_text();
    assert!(text.lines().all(|l| !l.ends_with([' ', '\t'])), "{text:?}");
    let back = Case::parse("a", &text).unwrap();
    assert_eq!(
        (back.args, back.inputs, back.dirs),
        (c.args, c.inputs, c.dirs)
    );
}

/// A command line is recorded and replays; a program that answers another
/// way fails it until it is recorded again, and the old answer goes.
#[cfg(unix)]
#[test]
fn records_and_updates() {
    use std::os::unix::fs::PermissionsExt;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("record-{}", std::process::id()));
    let (files, scratch) = (dir.join("files"), dir.join("scratch"));
    std::fs::create_dir_all(files.join("empty")).unwrap();
    std::fs::write(
        files.join("plan.json"),
        r#"{"ops":[{"op":"row.add"},{"op" : "row.add"},{"text":"op"}]}"#,
    )
    .unwrap();
    let program = |name: &str, script: &str| {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    };
    let one = program("one", "echo one \"$PWD\"; echo out >made; exit 3");
    let two = program("two", "echo two; exit 3");
    let odd = program("odd", "echo $$");
    let store = Store {
        root: dir.join("cases"),
    };
    let args = ["xlsx", "apply", "a\\b\n"].map(String::from);
    let new = new_case(&store, Some(&files), None, &args).unwrap();
    assert!(new.id.starts_with("xlsx/apply/"), "{}", new.id);
    assert_eq!(new.ops, ["row.add"]);

    assert!(record(&odd, &store, &new, &scratch).is_err());
    assert!(store.load().unwrap().is_empty());

    let c = record(&one, &store, &new, &scratch).unwrap();
    assert_eq!(c.exit, 3);
    assert_eq!(store.blob(&c.stdout).unwrap(), b"one {WORK}\n");
    assert_eq!(c.outputs, [("made".to_string(), sha256_hex(b"out\n"))]);
    let loaded = store.load().unwrap();
    assert_eq!((loaded.len(), loaded[0].text()), (1, c.text()));
    assert!(
        run_case(&one, &store, &loaded[0], &scratch)
            .unwrap()
            .is_empty()
    );

    assert_eq!(run_case(&two, &store, &c, &scratch).unwrap().len(), 2);
    let again = record(&two, &store, &c, &scratch).unwrap();
    assert!(again.outputs.is_empty());
    drop_unused(&store, &[c.stdout.clone(), c.stderr.clone()]).unwrap();
    assert!(store.blob(&c.stdout).is_err() && store.blob(&c.stderr).is_ok());
    std::fs::remove_dir_all(&dir).unwrap();
}
