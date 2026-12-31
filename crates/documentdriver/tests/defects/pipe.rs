//! Outputs that are named pipes.
use crate::files::*;
use crate::testdeck_test::{temp_dir, temp_file};
use gostd::json;
use std::os::unix::fs::{FileTypeExt, symlink};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

/// render (vsdx: pptx needs LibreOffice), media, apply and create write into a named pipe -o names, itself or
/// through a link: its reader gets the whole document, whose hash is
/// new_base for a document, and pipe and link stay what they were.
#[test]
fn out_is_a_pipe() {
    let html = temp_file("in.html", b"<p>One</p>");
    let mut commands: Vec<Vec<String>> = vec![
        vec!["docx".into(), "create".into(), "--html".into(), html],
        vec!["xlsx".into(), "create".into(), "--empty".into()],
        vec!["vsdx".into(), "create".into(), "--empty".into()],
    ];
    for f in &FORMATS {
        let base = (f.base)();
        let plan = f.plan(&(f.edit)(&base));
        commands.push(vec![f.name.into(), "apply".into(), base, plan]);
    }
    let render = ["vsdx", "render", &drawing(), "--page", "page0"];
    let svg = ["--renderer", "svg"];
    commands.push(render.iter().chain(&svg).map(|&a| a.into()).collect());
    let image = changed(&drawing(), &[("visio/media/image1.png", Some("picture"))]);
    let media = ["vsdx", "media", &image, "/visio/media/image1.png"];
    commands.push(media.map(String::from).to_vec());
    for args in &commands {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        into_pipe(&args, false);
        into_pipe(&args, true);
    }
}

/// into_pipe runs args with -o a new named pipe, or a link to one, and
/// checks what its reader gets and what is there afterwards.
fn into_pipe(args: &[&str], linked: bool) {
    let what = format!("{} {} linked={linked}", args[0], args[1]);
    let dir = temp_dir();
    let (pipe, link) = (format!("{dir}/pipe"), format!("{dir}/link"));
    assert!(
        Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .unwrap()
            .success()
    );
    if linked {
        symlink(&pipe, &link).unwrap();
    }
    let out = if linked { &link } else { &pipe };
    let (send, got) = mpsc::channel();
    let from = pipe.clone();
    std::thread::spawn(move || send.send(std::fs::read(from).unwrap()));
    let res = ok(&what, &[args, &["-o", out]].concat());
    let got = got.recv_timeout(Duration::from_secs(10)).expect(&what);
    let res = json::parse(res.as_bytes()).unwrap();
    assert_eq!(&field(&res, "saved"), out, "{what}");
    if args[1] == "render" {
        assert!(got.starts_with(b"\x89PNG"), "{what}");
    } else if args[1] == "media" {
        assert_eq!(got, b"picture", "{what}");
    } else {
        assert!(got.starts_with(b"PK"), "{what}");
        assert_eq!(field(&res, "new_base"), cli::hash(&got), "{what}");
    }
    let kind = |path: &str| std::fs::symlink_metadata(path).unwrap().file_type();
    assert!(kind(&pipe).is_fifo(), "{what}");
    assert!(!linked || kind(&link).is_symlink(), "{what}");
    let left = std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(left, 1 + usize::from(linked), "{what}");
}
