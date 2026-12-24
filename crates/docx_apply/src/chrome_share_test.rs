//! header.set, footer.set and their tracked deletion on a header or footer
//! part two sections name (section.set_boundary splits a section so): the
//! named section gets its own copy, and the other's story stays as it is.
use crate::laws_test::*;
use laws::TempDir;

const RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// FOOT is a footer with stored paragraph ids, a link and a bookmark;
/// LATE another author's insertion.
const FOOT: &str = r#"<w:p w14:paraId="1B000001"><w:r><w:t xml:space="preserve">See </w:t></w:r><w:hyperlink r:id="rId1"><w:r><w:t>the site</w:t></w:r></w:hyperlink></w:p><w:p w14:paraId="1B000002"><w:bookmarkStart w:id="7" w:name="foot"/><w:r><w:t>Foot two</w:t></w:r><w:bookmarkEnd w:id="7"/>"#;
const LATE: &str = r#"<w:ins w:id="40" w:author="Bea" w:date="2020-01-01T00:00:00Z"><w:r><w:t xml:space="preserve"> late</w:t></w:r></w:ins>"#;

/// shared_footer_doc writes a document of two sections that both name
/// word/footer1.xml, its content foot, and returns its path.
fn shared_footer_doc(foot: &str) -> (TempDir, String) {
    sections_doc(2, foot)
}

/// sections_doc is shared_footer_doc with n sections.
fn sections_doc(n: usize, foot: &str) -> (TempDir, String) {
    let sect = r#"<w:sectPr><w:footerReference w:type="default" r:id="rId1"/></w:sectPr>"#;
    let ns = format!(
        r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="{RELS}" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14""#
    );
    let rels = |inner: String| {
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{inner}</Relationships>"#
        )
    };
    let ends: String = (1..n)
        .map(|i| format!(r#"<w:p w14:paraId="0A00000{i}"><w:pPr>{sect}</w:pPr><w:r><w:t>One</w:t></w:r></w:p>"#))
        .collect();
    let members = [
        ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/></Types>"#.to_string()),
        ("_rels/.rels", rels(format!(r#"<Relationship Id="rId1" Type="{RELS}/officeDocument" Target="word/document.xml"/>"#))),
        ("word/_rels/document.xml.rels", rels(format!(r#"<Relationship Id="rId1" Type="{RELS}/footer" Target="footer1.xml"/>"#))),
        ("word/_rels/footer1.xml.rels", rels(format!(r#"<Relationship Id="rId1" Type="{RELS}/hyperlink" Target="https://example.com/" TargetMode="External"/>"#))),
        ("word/document.xml", format!(r#"<w:document {ns}><w:body>{ends}<w:p w14:paraId="0A00000{n}"><w:r><w:t>Two</w:t></w:r></w:p>{sect}</w:body></w:document>"#)),
        ("word/footer1.xml", format!("<w:ftr {ns}>{foot}</w:ftr>")),
    ]
    .map(|(name, body)| opc::ZipMember { name: name.into(), body });
    let dir = TempDir::new();
    let path = dir.file("doc.docx");
    std::fs::write(&path, opc::build_zip(&members).unwrap()).unwrap();
    (dir, path)
}

/// part is part name of the document at path, "" when it has none.
fn part(path: &str, name: &str) -> String {
    let b = laws::parts(path).unwrap().remove(name);
    String::from_utf8(b.unwrap_or_default()).unwrap()
}

/// texts are the texts of the paragraphs of a footer that have any.
fn texts(path: &str, name: &str) -> Vec<String> {
    let doc = ooxml_tree::parse(part(path, name).as_bytes()).unwrap();
    docx_model::XML { doc }
        .all_paragraphs()
        .into_iter()
        .map(|p| docx_model::paragraph_text(p, docx_model::View::Current).to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

#[test]
fn a_shared_story_is_copied() {
    let plain = format!("{FOOT}</w:p>");
    let late = format!("{FOOT}{LATE}</w:p>");
    let link = r#"<p>See <a href=\"https://example.com/\">"#;
    for (name, foot, mode, op, want) in [
        (
            "set first",
            &late,
            laws::DIRECT,
            r#""footer.set","at":"section:1","html":"<p>Own</p>""#.to_string(),
            &["Own"][..],
        ),
        (
            "set last",
            &late,
            laws::DIRECT,
            r#""footer.set","at":"section:final","html":"<p>Own</p>""#.into(),
            &["Own"],
        ),
        (
            "tracked set",
            &late,
            laws::TRACK,
            format!(
                r#""footer.set","at":"section:final","html":"{link}the site</a></p><p>Foot 2 late</p>""#
            ),
            &["See the site", "Foot 2 late"],
        ),
        (
            "paired set",
            &plain,
            laws::TRACK,
            format!(
                r#""footer.set","at":"section:final","html":"{link}our site</a></p><p>Foot two</p>""#
            ),
            &["See our site", "Foot two"],
        ),
        (
            "tracked delete",
            &late,
            laws::TRACK,
            r#""footer.delete","at":"section:1""#.into(),
            &[],
        ),
    ] {
        let (dir, input) = shared_footer_doc(foot);
        let out = dir.file("out.docx");
        run_plan(&input, &out, mode, &format!(r#"[{{"op":{op}}}]"#))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            part(&out, "/word/footer1.xml"),
            part(&input, "/word/footer1.xml"),
            "{name}: the other section's footer"
        );
        assert_eq!(texts(&out, "/word/footer2.xml"), want, "{name}");
        let main = part(&out, "/word/document.xml");
        assert_eq!(main.matches(r#"r:id="rId1""#).count(), 1, "{name}: {main}");
        let own = part(&out, "/word/footer2.xml");
        for id in [r#""1B00000"#, r#"w:id="40""#, "w:bookmark"] {
            assert!(!own.contains(id), "{name}: the copy keeps {id}: {own}");
        }
        assert!(
            !own.contains("w:hyperlink")
                || part(&out, "/word/_rels/footer2.xml.rels").contains("https://example.com/"),
            "{name}: the copy's link has no relationship"
        );
    }
}

#[test]
fn rejecting_gives_both_sections_their_story_back() {
    let (dir, input) = shared_footer_doc(&format!("{FOOT}</w:p>"));
    let out = dir.file("out.docx");
    run_plan(
        &input,
        &out,
        laws::TRACK,
        r#"[{"op":"footer.set","at":"section:final","html":"<p>Own</p>"}]"#,
    )
    .unwrap();
    run_plan(
        &out,
        &out,
        laws::DIRECT,
        r#"[{"op":"revision.reject","all":true}]"#,
    )
    .unwrap();
    for name in ["/word/footer1.xml", "/word/footer2.xml"] {
        assert_eq!(texts(&out, name), ["See the site", "Foot two"], "{name}");
    }
}

#[test]
fn a_shared_story_left_as_it_is_stays_shared() {
    let plain = format!("{FOOT}</w:p>");
    let same = r#""footer.set","at":"section:final","html":"<p>See <a href='https://example.com/'>the site</a></p><p>Foot two</p>""#;
    for (foot, mode, op, except) in [
        (&*plain, laws::DIRECT, same, ""),
        (&*plain, laws::TRACK, same, ""),
        (
            "<w:p/>",
            laws::TRACK,
            r#""footer.delete","at":"section:1""#,
            "",
        ),
        (
            &*plain,
            laws::DIRECT,
            r#""footer.delete","at":"section:final""#,
            "/word/document.xml",
        ),
    ] {
        let (dir, input) = shared_footer_doc(foot);
        let out = dir.file("out.docx");
        run_plan(&input, &out, mode, &format!(r#"[{{"op":{op}}}]"#)).unwrap();
        laws::same_parts(&input, &out, except).unwrap_or_else(|e| panic!("{mode} {op}: {e}"));
    }
}

/// A change of a footer's paragraph, stored without an id, is listed at its
/// address; one of the footer outside its paragraphs is one of each section
/// that names it, a copy made for one section of that one only.
#[test]
fn a_shared_story_is_reported_for_each_section() {
    let foot = format!("<w:p><w:r><w:t>Foot</w:t></w:r>{LATE}</w:p>");
    let boxed = format!(
        r#"<w:p><w:r><w:t>Foot</w:t></w:r><w:r><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml"><v:textbox><w:txbxContent>{foot}</w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>"#
    );
    // A text box that is the footer's second drawing until the first goes.
    let second = r#"<w:p w14:paraId="1B000001"><w:ins w:id="41" w:author="Bea" w:date="2020-01-01T00:00:00Z"><w:r><w:pict/></w:r></w:ins><w:r><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml"><v:textbox><w:txbxContent><w:p w14:paraId="1B000002"/></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>"#.to_string();
    let accept = r#""revision.accept","all":true"#;
    for (foot, op, want) in [
        (&foot, accept, &[][..]),
        (&boxed, accept, &[]),
        (&second, r#""revision.reject","all":true"#, &[1, 2, 3]),
        (
            &foot,
            r#""footer.set","at":"section:1","html":"<p>Own</p>""#,
            &[1],
        ),
        (
            &foot,
            r#""footer.set","at":"section:final","html":"<p>Own</p>""#,
            &[3],
        ),
    ] {
        let (_dir, input) = sections_doc(3, foot);
        let base = docx_read::source_hash(&read_file(&input));
        let plan = format!(
            r#"{{"base":"{base}","author":"Ann","change_mode":"direct","ops":[{{"op":{op}}}]}}"#
        );
        let opt = crate::Options {
            view: view_opt(),
            ..Default::default()
        };
        let r = run_text(&input, &plan, opt).unwrap();
        let (before, after) = (&r.stories_before, &r.stories_after);
        assert!(
            before.len() == 3 && before[&1] == before[&2] && before[&1] == before[&3],
            "{op}: the sections do not show one story before: {before:x?}"
        );
        let changed: Vec<i64> = (1..=3).filter(|n| before.get(n) != after.get(n)).collect();
        assert_eq!(changed, want, "{op}");
        let own: Vec<_> = r.changed.iter().filter(|p| !p.starts_with("0A")).collect();
        assert!(!own.is_empty(), "{op}: {:?}", r.changed);
    }
}

/// The copy made for a section the same plan split off goes with the split.
#[test]
fn a_copy_made_and_dropped_in_one_plan() {
    let (dir, input) = shared_footer_doc(&format!("{FOOT}</w:p>"));
    let out = dir.file("out.docx");
    let split = r#"{"op":"section.set_boundary","at":"0A000002"},{"op":"footer.set","at":"section:0A000002","html":"<p>Own</p>"}"#;
    run_plan(&input, &out, laws::DIRECT, &format!("[{split}]")).unwrap();
    assert_eq!(texts(&out, "/word/footer2.xml"), ["Own"]);
    let undo = r#"{"op":"section.set_boundary","at":"0A000002","remove":true}"#;
    run_plan(&input, &out, laws::DIRECT, &format!("[{split},{undo}]")).unwrap();
    laws::same_parts(&input, &out, "/word/document.xml").unwrap();
}

/// One plan copies shared parts up to STORY_COPY_LIMIT: the
/// operation that would pass it is refused, the two copies before it are
/// not, and nothing is written.
#[test]
fn copies_are_bounded() {
    let filler: String = (0..docx_edit::STORY_COPY_LIMIT * 2 / 5 / 8)
        .map(|i| format!("{i:08x}"))
        .collect();
    let (dir, input) = sections_doc(4, &format!("<w:p/><!--{filler}-->"));
    let out = dir.file("out.docx");
    let set = |n: usize| format!(r#"{{"op":"footer.set","at":"section:{n}","html":"<p>Own</p>"}}"#);
    for mode in [laws::DIRECT, laws::TRACK] {
        let _ = std::fs::remove_file(&out);
        let ops = format!("[{},{},{}]", set(1), set(2), set(3));
        let refused = run_plan(&input, &out, mode, &ops).unwrap_err();
        let d = refusal(&refused).unwrap();
        assert_eq!(
            (&*d.code, d.message.contains("more than 64 MB")),
            ("operation_failed", true)
        );
        laws::same_parts(&input, &out, "").unwrap();
    }
}

/// Three changed paragraphs of a footer three sections show are listed once
/// each, with the smallest block of the footer that holds them.
#[test]
fn a_story_paragraph_has_its_own_markup() {
    let p = |id: u8, text: &str| {
        format!(r#"<w:p w14:paraId="1B00000{id}"><w:r><w:t>{text}</w:t></w:r></w:p>"#)
    };
    let foot = format!(
        r#"{}{}{}<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="900"/></w:tblGrid><w:tr><w:tc><w:tcPr/>{}</w:tc></w:tr></w:tbl>{}"#,
        p(1, "old one"),
        p(2, "kept"),
        p(3, "old three"),
        p(4, "old four"),
        p(5, "")
    );
    let (_dir, input) = sections_doc(3, &foot);
    let base = docx_read::source_hash(&read_file(&input));
    let ops = [1, 3, 4].map(|id| {
        format!(
            r#"{{"op":"text.revise","at":"1B00000{id}","edits":[{{"select":"old","with":"new"}}]}}"#
        )
    });
    let plan = format!(
        r#"{{"base":"{base}","author":"Ann","change_mode":"direct","ops":[{}]}}"#,
        ops.join(",")
    );
    let opt = crate::Options {
        view: view_opt(),
        ..Default::default()
    };
    let r = run_text(&input, &plan, opt).unwrap();
    let markup: Vec<(&str, &str)> = r.markup.iter().map(|(id, m)| (&**id, &**m)).collect();
    let want = [
        ("1B000001", r#"<p id="1B000001">new one</p>"#),
        ("1B000003", r#"<p id="1B000003">new three</p>"#),
        ("1B000004", r#"<p id="1B000004">new four</p>"#),
    ];
    assert_eq!(markup, want);
    assert_eq!(r.changed, want.map(|(id, _)| id));
}
