//! File names that are not UTF-8, through the program: it opens and writes
//! exactly the file it is given, never one whose name looks the same. With
//! DD_GO set to the Go program, each command does there what it does here.
#![cfg(target_os = "linux")]
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;

/// The files under a directory, by their exact names.
type Files = BTreeMap<Vec<u8>, Vec<u8>>;

/// Collects the files under dir, named from root.
fn files(root: &Path, dir: &Path, out: &mut Files) {
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.is_dir() {
            files(root, &path, out);
        } else {
            out.insert(
                path.strip_prefix(root)
                    .unwrap()
                    .as_os_str()
                    .as_bytes()
                    .to_vec(),
                std::fs::read(&path).unwrap(),
            );
        }
    }
}

/// What a command left behind.
#[derive(PartialEq)]
struct Done {
    code: Option<i32>,
    stdout: String,
    stderr: String,
    files: Files,
}

/// Runs bin with args in dir.
fn run(bin: &OsStr, dir: &Path, args: &[&[u8]]) -> Done {
    let out = Command::new(bin)
        .args(args.iter().map(|a| OsStr::from_bytes(a)))
        .current_dir(dir)
        .output()
        .unwrap();
    let mut left = Files::new();
    files(dir, dir, &mut left);
    Done {
        code: out.status.code(),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
        files: left,
    }
}

/// The minimal deck as a package.
fn deck() -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/decks/minimal");
    let mut parts = Files::new();
    files(&root, &root, &mut parts);
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    opc::build_zip(
        &parts
            .into_iter()
            .map(|(n, b)| opc::ZipMember {
                name: text(n),
                body: text(b),
            })
            .collect::<Vec<_>>(),
    )
    .unwrap()
}

/// A command, its exit code, the files it writes, and a part of what it says.
type Step<'a> = (&'a [&'a [u8]], i32, &'a [&'a [u8]], &'a str);

#[test]
fn exact_names() {
    let title: &[u8] = br#"{"ops":[{"op":"document.set_properties","title":"New"}]}"#;
    let tracked: &[u8] =
        br#"{"change_mode":"direct","ops":[{"op":"document.set_properties","title":"New"}]}"#;
    let cells: &[u8] =
        "{\"ops\":[{\"op\":\"range.set\",\"at\":\"Sheet1!A1\",\"values\":[[\"x\u{fffd}y\"]]}]}"
            .as_bytes();
    let decoy = "b\u{fffd}.xlsx".as_bytes();
    let given: [(&[u8], &[u8]); 7] = [
        (b"d\xff/in\xc3.html", b"<p>One</p>"),
        (b"\xfe.pptx", &deck()),
        (b"t\xff.json", title),
        (b"d\xfe.json", tracked),
        (b"c\xff.json", cells),
        (decoy, b"kept"),
        ("d\u{fffd}/kept".as_bytes(), b"kept"),
    ];
    let steps: &[Step] = &[
        (
            &[
                b"docx",
                b"create",
                b"--html",
                b"d\xff/in\xc3.html",
                b"-o",
                b"d\xff/a\xff.docx",
            ],
            0,
            &[b"d\xff/a\xff.docx"],
            "d\u{fffd}/a\u{fffd}.docx",
        ),
        (
            &[
                b"docx",
                b"create",
                b"--html",
                b"d\xff/in\xc3.html",
                b"-o",
                b"d\xff/a\xfe.docx",
            ],
            0,
            &[b"d\xff/a\xfe.docx"],
            "",
        ),
        (
            &[
                b"docx",
                b"validate",
                b"d\xff/a\xff.docx",
                b"--against=d\xff/a\xfe.docx",
            ],
            0,
            &[],
            "",
        ),
        (
            &[b"docx", b"diff", b"d\xff/a\xff.docx", b"d\xff/a\xfe.docx"],
            0,
            &[],
            "",
        ),
        (
            &[b"docx", b"apply", b"d\xff/a\xff.docx", b"d\xfe.json"],
            0,
            &[b"d\xff/a\xff.docx"],
            "a\u{fffd}.docx",
        ),
        (&[b"read", b"d\xff/a\xff.docx"], 0, &[], "One"),
        (
            &[b"docx", b"find", b"d\xff/a\xff.docx", b"\xff"],
            0,
            &[],
            "\"matches\":[]",
        ),
        (
            &[
                b"pptx",
                b"apply",
                b"\xfe.pptx",
                b"t\xff.json",
                b"-o",
                b"\xff.pptx",
            ],
            0,
            &[b"\xff.pptx"],
            "\"\u{fffd}.pptx\"",
        ),
        (&[b"pptx", b"read", b"\xff.pptx"], 0, &[], ""),
        (
            &[b"xlsx", b"create", b"--empty", b"-o", b"b\xff.xlsx"],
            0,
            &[b"b\xff.xlsx"],
            "",
        ),
        (
            &[
                b"xlsx",
                b"apply",
                b"b\xff.xlsx",
                b"c\xff.json",
                b"-o",
                b"b\xfe.xlsx",
            ],
            0,
            &[b"b\xfe.xlsx"],
            "",
        ),
        // A byte that is not text is not the character it is shown as.
        (
            &[b"xlsx", b"find", b"b\xfe.xlsx", b"x\xffy"],
            0,
            &[],
            "\"matches\":[]",
        ),
        (
            &[b"xlsx", b"find", b"b\xfe.xlsx", "x\u{fffd}y".as_bytes()],
            0,
            &[],
            "Sheet1!A1",
        ),
        (
            &[
                b"vsdx",
                b"create",
                b"--empty",
                b"--clock=2020-01-02T03:04:05Z",
                b"-o",
                b"v\xed\xa0\x80.vsdx",
            ],
            0,
            &[b"v\xed\xa0\x80.vsdx"],
            "v\u{fffd}\u{fffd}\u{fffd}.vsdx",
        ),
        (
            &[
                b"vsdx",
                b"apply",
                b"--clock=2020-01-02T03:04:05Z",
                b"v\xed\xa0\x80.vsdx",
                b"t\xff.json",
                b"-o",
                b"d\xff/v\xff.vsdx",
            ],
            0,
            &[b"d\xff/v\xff.vsdx"],
            "",
        ),
        (
            &[
                b"vsdx",
                b"render",
                b"d\xff/v\xff.vsdx",
                b"--page",
                b"page0",
                b"--renderer=svg",
                b"-o",
                b"p\xff.png",
            ],
            0,
            &[b"p\xff.png"],
            "",
        ),
        (
            &[b"read", b"no\xff.xlsx"],
            1,
            &[],
            "open no\u{fffd}.xlsx: no such file or directory",
        ),
        (
            &[b"xlsx", b"read", b"b\xff.xlsx", b"--n\xff"],
            2,
            &[],
            "unknown flag --n\u{fffd}",
        ),
        (
            &[b"\xe2\x82b", b"x"],
            2,
            &[],
            r#"unknown command \"\\xe2\\x82b\""#,
        ),
        (
            &[
                b"xlsx",
                b"apply",
                b"b\xff.xlsx",
                b"c\xff.json",
                b"-o",
                b"no\xff/o.xlsx",
            ],
            1,
            &[],
            "no\u{fffd}/",
        ),
        // A character that looks like a stand-in for a byte is itself.
        (
            &[
                b"xlsx",
                b"create",
                b"--empty",
                b"-o",
                "\u{10ffab}.xlsx".as_bytes(),
            ],
            0,
            &["\u{10ffab}.xlsx".as_bytes()],
            "\u{10ffab}.xlsx",
        ),
        (
            &[b"xlsx", b"read", "\u{10ffab}.xlsx".as_bytes(), b"--\xab"],
            2,
            &[],
            "--\u{fffd}",
        ),
        (
            &[
                b"xlsx",
                b"apply",
                "\u{10ffab}.xlsx".as_bytes(),
                b"c\xff.json",
            ],
            0,
            &["\u{10ffab}.xlsx".as_bytes()],
            "\u{10ffab}.xlsx",
        ),
    ];
    let bins = [
        Some(env!("CARGO_BIN_EXE_documentdriver").into()),
        std::env::var_os("DD_GO"),
    ];
    let mut seen: Vec<Vec<Done>> = Vec::new();
    for bin in bins.iter().flatten() {
        let dir = gostd::os::mkdir_temp("names-").unwrap();
        let root = Path::new(dir.path());
        for (name, body) in given {
            let path = root.join(OsStr::from_bytes(name));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        }
        let mut before = Files::new();
        files(root, root, &mut before);
        let mut all = Vec::new();
        for (args, code, writes, says) in steps {
            let what = args
                .iter()
                .map(|a| a.escape_ascii().to_string())
                .collect::<Vec<_>>()
                .join(" ");
            let done = run(bin, root, args);
            assert!(
                done.code == Some(*code),
                "{what}: {:?} {}",
                done.code,
                done.stderr
            );
            assert!(
                format!("{}{}", done.stdout, done.stderr).contains(says),
                "{what}: {}{}",
                done.stdout,
                done.stderr
            );
            let changed: Vec<_> = done
                .files
                .iter()
                .filter(|(n, b)| before.get(*n) != Some(b))
                .map(|(n, _)| n.as_slice())
                .collect();
            assert!(
                changed == *writes,
                "{what}: wrote {:?}",
                changed
                    .iter()
                    .map(|n| n.escape_ascii().to_string())
                    .collect::<Vec<_>>()
            );
            assert!(
                before.keys().all(|n| done.files.contains_key(n)),
                "{what}: a file is gone"
            );
            before = done.files.clone();
            all.push(done);
        }
        seen.push(all);
    }
    if let [rust, go] = &seen[..] {
        for ((args, ..), (r, g)) in steps.iter().zip(rust.iter().zip(go)) {
            let what = args
                .iter()
                .map(|a| a.escape_ascii().to_string())
                .collect::<Vec<_>>()
                .join(" ");
            assert_eq!((&r.stdout, &r.stderr), (&g.stdout, &g.stderr), "{what}");
            assert!(r.files == g.files, "{what}: the files differ from Go's");
        }
    }
}
