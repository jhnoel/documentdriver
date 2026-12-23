//! What xml, read and find print: text, lists of one kind and hints.

/// A document of a table and three paragraphs.
const HTML: &str = "<table><tr><td>x</td><td>y</td></tr><tr><td>z</td><td>w</td></tr></table><p>one</p><p>two</p><p>three</p>";

/// printed is what a command line prints, its errors when it fails.
fn printed(args: &[&str]) -> String {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = crate::app("").run(&args, &mut out, &mut err);
    let shown = if code == cli::EXIT_OK { out } else { err };
    String::from_utf8(shown).expect("text")
}

/// document writes HTML's document to a directory and returns its path.
fn document(dir: &laws::TempDir) -> String {
    let path = dir.file("in.docx");
    std::fs::write(&path, docx_create::build(HTML).expect("builds")).expect("writes");
    path
}

#[test]
fn xml_takes_part_names_and_addresses() {
    let dir = laws::TempDir::new();
    let file = document(&dir);
    let xml = |at: &str| printed(&["xml", &file, at]);
    let main = xml("/word/document.xml");
    assert!(main.contains("<w:body>"), "{main}");
    assert_eq!(xml("word/document.xml"), main);
    assert_eq!(xml("WORD/Document.xml"), main);
    for (at, start, holds, lacks) in [
        ("table:1", "<w:tbl>", "z", "one"),
        ("table:1/row:2", "<w:tr", "z", "x"),
        ("table:1/row:2/cell:2", "<w:tc>", "w", "z"),
    ] {
        let got = xml(at);
        let has = |text: &str| got.contains(&format!(">{text}</w:t>"));
        assert!(got.starts_with(start), "{at}: {got}");
        assert!(has(holds) && !has(lacks), "{at}: {got}");
    }
    for at in ["table:2", "table:1/row:3", "table:"] {
        assert!(xml(at).contains("\"not_found\""), "{at}");
    }
}

#[test]
fn text_says_where_limit_cut() {
    let dir = laws::TempDir::new();
    let file = document(&dir);
    let read = |limit: &str| printed(&["read", &file, "--format", "text", "--limit", limit]);
    let find = |limit: &str| printed(&["find", &file, "", "--format", "text", "--limit", limit]);
    for (what, whole, cut) in [
        ("read", read("0"), read("5")),
        ("find", find("0"), find("5")),
    ] {
        assert!(
            whole.contains("three") && !whole.contains("--limit"),
            "{what}: {whole}"
        );
        assert!(cut.contains("one") && !cut.contains("two"), "{what}: {cut}");
        let last = cut.lines().last().expect("a line");
        assert!(
            last.contains("more after") && last.contains("--limit cut"),
            "{what}: {last}"
        );
    }
}

#[test]
fn tables_and_sections_are_kinds() {
    let dir = laws::TempDir::new();
    let file = document(&dir);
    let read = |args: &[&str]| {
        let out = printed(&[&["read", file.as_str()], args].concat());
        gostd::json::parse(out.as_bytes()).expect("JSON")
    };
    let whole = read(&[]);
    for kind in ["tables", "sections"] {
        let listed = read(&["--kind", kind]);
        assert!(listed.get(kind).is_some(), "{kind}");
        for key in [kind, "shared_cell_properties"] {
            if kind == "tables" || key == kind {
                assert_eq!(listed.get(key), whole.get(key), "{kind}: {key}");
            }
        }
        assert!(listed.get("markup").is_none(), "{kind}");
    }
    for kind in ["markup", "all", "text", "paragraphs"] {
        let refused = printed(&["read", &file, "--kind", kind]);
        for part in ["\"usage\"", "without --kind", "--format text"] {
            assert!(refused.contains(part), "{kind}: {refused}");
        }
    }
}
