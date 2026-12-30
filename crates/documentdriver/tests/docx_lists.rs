//! Every list definition docx writes has the same levels, whichever
//! command or operation made it.
use std::path::{Path, PathBuf};
use std::process::Command;

/// A directory of its own under the temporary one, removed when dropped.
struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        // A directory left behind harms nothing.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs docx with args in dir and gives what it prints.
fn docx(dir: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_documentdriver"))
        .current_dir(dir)
        .arg("docx")
        .args(args)
        .output()
        .unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    assert!(out.status.success(), "{args:?}: {}", text(out.stderr));
    text(out.stdout)
}

/// The levels of the one list definition of the document name.
fn levels(dir: &Path, name: &str) -> String {
    let xml = docx(dir, &["xml", name, "/word/numbering.xml"]);
    assert_eq!(xml.matches("<w:abstractNum ").count(), 1, "{name}: {xml}");
    let from = xml.find("<w:lvl ").unwrap();
    let levels = &xml[from..xml.find("</w:abstractNum>").unwrap()];
    assert_eq!(levels.matches("<w:lvl ").count(), 9, "{name}: {levels}");
    levels.to_string()
}

/// The address of the first paragraph read shows.
fn id_of(read: &str) -> &str {
    let (_, rest) = read.split_once(r#"<p id=\""#).unwrap();
    rest.split_once('\\').unwrap().0
}

#[test]
fn definitions_have_the_levels_of_create() {
    let dir = std::env::temp_dir().join(format!("docx-lists-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dir = Dir(dir);
    let dir = dir.0.as_path();
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    write("plain.html", "<p>One</p><p>Two</p>");
    docx(dir, &["create", "--html", "plain.html", "-o", "plain.docx"]);
    let read = docx(dir, &["read", "plain.docx", "--ids"]);
    let id = id_of(&read);
    for (format, tag) in [
        ("bullet", "ul"),
        ("decimal", r#"ol type="1""#),
        ("lower_letter", r#"ol type="a""#),
        ("upper_letter", r#"ol type="A""#),
        ("lower_roman", r#"ol type="i""#),
        ("upper_roman", r#"ol type="I""#),
    ] {
        let list = format!("<{tag}><li>Item</li></{}>", &tag[..2]);
        write("list.html", &list);
        docx(dir, &["create", "--html", "list.html", "-o", "want.docx"]);
        let want = levels(dir, "want.docx");
        assert!(
            want.contains(r#"<w:ind w:left="1440" w:hanging="360"/>"#),
            "{want}"
        );
        let list = list.replace('"', r#"\""#);
        for op in [
            format!(r#""op":"list.set","at":"{id}","format":"{format}""#),
            format!(r#""op":"header.set","at":"section:1","kind":"default","html":"{list}""#),
            format!(r#""op":"footer.set","at":"section:1","kind":"default","html":"{list}""#),
        ] {
            for mode in ["direct", "track"] {
                write(
                    "plan.json",
                    &format!(r#"{{"author":"Ann","change_mode":"{mode}","ops":[{{{op}}}]}}"#),
                );
                docx(dir, &["apply", "plain.docx", "plan.json", "-o", "out.docx"]);
                assert_eq!(levels(dir, "out.docx"), want, "{mode} {op}");
            }
        }
        // A definition the document has stays as it is beside the new one.
        let read = docx(dir, &["read", "want.docx", "--ids"]);
        let item = id_of(&read);
        write(
            "plan.json",
            &format!(
                r#"{{"change_mode":"direct","ops":[{{"op":"list.set","at":"{item}","format":"{format}","start":4}}]}}"#
            ),
        );
        docx(dir, &["apply", "want.docx", "plan.json", "-o", "out.docx"]);
        let xml = docx(dir, &["xml", "out.docx", "/word/numbering.xml"]);
        let started = want.replacen(r#"<w:start w:val="1"/>"#, r#"<w:start w:val="4"/>"#, 1);
        assert_eq!(xml.matches("<w:abstractNum ").count(), 2, "{xml}");
        assert!(xml.contains(&want) && xml.contains(&started), "{xml}");
    }
}
