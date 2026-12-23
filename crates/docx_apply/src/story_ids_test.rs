//! The addresses of paragraphs in headers, footers and notes: derived where
//! the file stores no id, numbered where it repeats one.
use crate::damaged_packages_test::{open, with};
use crate::laws_find_test::find_in;
use crate::laws_test::{main_xml, read_file, run_plan, write_docx};
use laws::{DIRECT, TRACK, TempDir};

/// BODY is two paragraphs, the second for the notes.
const BODY: &str = concat!(
    r#"<w:p w14:paraId="0000000A"><w:r><w:t>old body</w:t></w:r></w:p>"#,
    r#"<w:p w14:paraId="0000000B"><w:r><w:t>last</w:t></w:r></w:p>"#,
);

/// part_of is the name and the text of the part of the document at path
/// whose name holds word.
fn part_of(path: &str, word: &str) -> (String, String) {
    let pkg = open(path);
    let mut names = pkg.names().into_iter();
    let name = names.find(|n| n.contains(word) && !n.contains("_rels"));
    let name = name.unwrap();
    let bytes = pkg.part(&name).unwrap().bytes().unwrap();
    (name, String::from_utf8(bytes).unwrap())
}

/// old_document is a document whose header and footnote hold paragraphs,
/// each w14:paraId of theirs replaced by id.
fn old_document(id: &str) -> (TempDir, String) {
    let (_dir, path) = write_docx(BODY);
    let setup = r#"[
      {"op":"header.set","at":"section:1","html":"<p>old head</p><p>old second</p>"},
      {"op":"text.insert","at":"0000000B","position":"after","html":"<footnote>old note</footnote>"}]"#;
    run_plan(&path, &path, DIRECT, setup).unwrap();
    let mut out = (_dir, path);
    for word in ["header", "footnotes"] {
        let (name, xml) = part_of(&out.1, word);
        let mut pieces = xml.split(r#" w14:paraId=""#);
        let mut text = pieces.next().unwrap().to_string();
        for piece in pieces {
            text += id;
            text += piece.split_once('"').unwrap().1;
        }
        out = with(&out.1, &name[1..], text.as_bytes());
    }
    out
}

/// addresses are the addresses find lists the word old at.
fn addresses(path: &str) -> Vec<String> {
    find_in(path, "old").into_iter().map(|m| m.at).collect()
}

/// repairs is how many ids read says the document at path does not store.
fn repairs(path: &str) -> usize {
    let res = docx_read::read(&read_file(path), "document", "", &Default::default()).unwrap();
    let text = docx_read::encode_result(res, false).unwrap();
    let n = text.split_once(r#""id_repairs_needed":"#).unwrap().1;
    n.split([',', '}']).next().unwrap().parse().unwrap()
}

/// A paragraph stored without an id has an address, which operations take
/// and any save stores.
#[test]
fn derived_ids_are_stored() {
    let (dir, src) = old_document("");
    let out = dir.file("out.docx");
    let all = addresses(&src);
    assert_eq!(all.len(), 4, "{all:?}");
    assert!(repairs(&src) >= 3);
    for mode in [DIRECT, TRACK] {
        for (i, at) in all.iter().enumerate() {
            let op =
                format!(r#"[{{"op":"text.replace","at":"{at}","select":"old","with":"new"}}]"#);
            run_plan(&src, &out, mode, &op).unwrap();
            let mut left = all.clone();
            left.remove(i);
            assert_eq!(addresses(&out), left, "{mode} {at}");
            assert_eq!(repairs(&out), 0, "{mode} {at}");
        }
    }
    let op = r#"[{"op":"text.replace","at":"document","select":"old","with":"new","all":true}]"#;
    run_plan(&src, &out, DIRECT, op).unwrap();
    assert_eq!(addresses(&out), Vec::<String>::new());
}

/// A plan that changes nothing stores no id.
#[test]
fn a_plan_without_effect_stores_nothing() {
    let (dir, src) = old_document("");
    let out = dir.file("out.docx");
    let op = r#"[{"op":"text.replace","at":"0000000A","select":"old","with":"old"}]"#;
    run_plan(&src, &out, DIRECT, op).unwrap();
    assert!(!std::path::Path::new(&out).exists() || read_file(&out) == read_file(&src));
}

/// Paragraphs that share a stored id are numbered over the whole document,
/// the body first, and keep what they store.
#[test]
fn repeated_ids_are_numbered() {
    let (dir, src) = old_document(r#" w14:paraId="0000000A""#);
    let out = dir.file("out.docx");
    let all = addresses(&src);
    assert_eq!(all[..3], ["0000000A", "0000000A~2", "0000000A~3"]);
    let op = r#"[{"op":"text.replace","at":"0000000A~3","select":"old","with":"new"}]"#;
    run_plan(&src, &out, DIRECT, op).unwrap();
    assert!(main_xml(&out).contains("old body"));
    let head = part_of(&out, "header").1;
    assert!(
        head.contains("old head") && !head.contains("old second"),
        "{head}"
    );
    assert_eq!(head.matches(r#"w14:paraId="0000000A""#).count(), 2);
}

/// Two paragraphs without ids joined in a header leave the address of the
/// one whose text stays.
#[test]
fn a_join_keeps_a_derived_id() {
    let (dir, src) = old_document("");
    let out = dir.file("out.docx");
    let all = addresses(&src);
    let op = format!(
        r#"[{{"op":"paragraph.delete","at":"{}"}},{{"op":"revision.accept","all":true}}]"#,
        all[1]
    );
    run_plan(&src, &out, TRACK, &op).unwrap();
    assert_eq!(addresses(&out), [&all[..1], &all[2..]].concat());
    assert_eq!(repairs(&out), 0);
}

/// Separator notes are not content: a save leaves them as they are, and
/// nothing counts their paragraphs.
#[test]
fn separator_notes_stay() {
    let (dir, src) = old_document("");
    let out = dir.file("out.docx");
    // The separators of the footnotes part, before its first own note.
    let separators = |path: &str| {
        let xml = part_of(path, "footnotes").1;
        let start = xml.find("<w:footnote ").unwrap();
        let end = xml.find("old note").unwrap();
        xml[start..end]
            .rsplit_once("<w:footnote ")
            .unwrap()
            .0
            .to_string()
    };
    let before = separators(&src);
    assert!(
        before.contains("<w:separator/>") && !before.contains("paraId"),
        "{before}"
    );
    assert_eq!(repairs(&src), 3);
    let op = r#"[{"op":"text.replace","at":"0000000A","select":"old","with":"new"}]"#;
    for mode in [DIRECT, TRACK] {
        run_plan(&src, &out, mode, op).unwrap();
        assert_eq!(separators(&out), before);
        assert_eq!(repairs(&out), 0);
    }
}
