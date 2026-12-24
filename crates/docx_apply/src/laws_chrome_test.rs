//! The change-mode laws of header.set, footer.set, header.delete and
//! footer.delete.
use crate::laws_test::*;
use crate::section_header_test::{header_doc, part};
use docx_model as model;
use laws::{ModeClass, ModeSuite, TempDir};

/// chrome_suite is a header or footer operation's change-mode law; the
/// guards are track mode's documented refusals.
fn chrome_suite(class: ModeClass, ops: &str) -> ModeSuite<'static> {
    ModeSuite {
        class,
        guarded: Some(Box::new(|mode, e| {
            mode == laws::TRACK && refusal(e).is_some_and(|d| d.code == "refused_in_mode")
        })),
        ..joined_suite(ops, ops)
    }
}

/// story_refs are the stories the sections of the document at path
/// reference explicitly: section number, header or footer, and kind.
fn story_refs(path: &str) -> Vec<(usize, &'static str, String)> {
    let d = model::open_document(&read_file(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut out = Vec::new();
    for (i, sect) in docx_view::sect_pr_nodes(&d.xml).into_iter().enumerate() {
        for c in sect.elements_seq() {
            let word = ["header", "footer"]
                .into_iter()
                .find(|w| model::is_w(c, &format!("{w}Reference")));
            let kind = model::attr(c, "type")
                .filter(|k| !k.is_empty())
                .map_or("default".into(), String::from);
            out.extend(word.map(|word| (i + 1, word, kind)));
        }
    }
    out
}

/// The law holds on every explicit story of the inputs: a replacement that
/// deletes the equations and placeholders the story holds, and the
/// deletion (which leaves an accepted story empty in track mode).
#[test]
fn chrome_laws() {
    let (mut sets, mut deletes) = (0, 0);
    for input in law_inputs() {
        for (n, word, kind) in story_refs(&input) {
            let at = format!(r#""at":"section:{n}","kind":"{kind}""#);
            let set = |delete: &str| {
                format!(
                    r#"[{{"op":"{word}.set",{at},"html":"<p>New <b>{word}</b> <page-number/></p><p>two</p>"{delete}}}]"#
                )
            };
            // The refusal of a plan that names nothing to delete lists what
            // the story holds.
            let mut ops = set("");
            let probe = run_plan(
                &input,
                &TempDir::new().file("probe.docx"),
                laws::DIRECT,
                &ops,
            );
            let left = probe.err().and_then(|e| refusal(&e)).and_then(|d| {
                Some(
                    d.message
                        .strip_prefix("html leaves out ")?
                        .split_once(": send each back")?
                        .0
                        .to_string(),
                )
            });
            if let Some(left) = left {
                ops = set(&format!(
                    r#","delete":["{}"]"#,
                    left.replace(", ", r#"",""#)
                ));
            }
            chrome_suite(ModeClass::Whole, &ops).check(&input);
            sets += 1;
            if n == 1 {
                chrome_suite(
                    ModeClass::OwnPath,
                    &format!(r#"[{{"op":"{word}.delete",{at}}}]"#),
                )
                .check(&input);
                deletes += 1;
            }
        }
    }
    assert_eq!((sets, deletes), (6, 4), "the stories set and deleted");
}

/// The settings part of a document whose even and odd headers are on, or
/// off.
fn settings(on: bool) -> String {
    let on = if on { "<w:evenAndOddHeaders/>" } else { "" };
    format!(
        r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{on}<w:defaultTabStop w:val="720"/></w:settings>"#
    )
}

/// The law holds for the stories of first and even pages: one the section
/// has, replaced and deleted, and one it lacks, made.
#[test]
fn first_and_even_laws() {
    let story = r#"<w:p w14:paraId="0000AAAA"><w:r><w:t>Old</w:t></w:r></w:p>"#;
    for kind in ["first", "even"] {
        let (dir, input) = header_doc(kind, story, &settings(true));
        let at = format!(r#""at":"section:1","kind":"{kind}""#);
        for word in ["header", "footer"] {
            let set = format!(r#"[{{"op":"{word}.set",{at},"html":"<p>New</p><p>two</p>"}}]"#);
            for mode in [laws::DIRECT, laws::TRACK] {
                let out = dir.file("out.docx");
                run_plan(&input, &out, mode, &set).unwrap_or_else(|e| panic!("{mode} {set}: {e}"));
                assert!(
                    story_refs(&out).contains(&(1, word, kind.to_string())),
                    "{mode} {set}"
                );
            }
            // Rejecting a tracked plan that made a story leaves it, empty.
            if word == "header" {
                chrome_suite(ModeClass::Whole, &set).check(&input);
            }
        }
        let delete = format!(r#"[{{"op":"header.delete",{at}}}]"#);
        chrome_suite(ModeClass::OwnPath, &delete).check(&input);
    }
}

/// An even page's story turns the setting on, in a settings part of the
/// document or a new one, and deleting it in the same plan turns it off
/// again. A tracked plan is refused while the setting is off.
#[test]
fn an_even_story_turns_the_setting_on() {
    for stored in [settings(false), String::new()] {
        let (dir, input) = header_doc("default", "<w:p/>", &stored);
        let out = dir.file("out.docx");
        for word in ["header", "footer"] {
            let set = format!(
                r#"{{"op":"{word}.set","at":"section:1","kind":"even","html":"<p>Even</p>"}}"#
            );
            run_plan(&input, &out, laws::DIRECT, &format!("[{set}]")).unwrap();
            let now = part(&out, "/word/settings.xml");
            assert_eq!(now.matches("<w:evenAndOddHeaders").count(), 1, "{now}");
            // Set again, it writes nothing.
            let before = read_file(&out);
            run_plan(&out, &out, laws::DIRECT, &format!("[{set}]")).unwrap();
            assert!(read_file(&out) == before, "{word} set again");
            let delete = format!(r#"{{"op":"{word}.delete","at":"section:1","kind":"even"}}"#);
            run_plan(&input, &out, laws::DIRECT, &format!("[{set},{delete}]")).unwrap();
            let pkg = opc::open(&out).unwrap();
            assert_eq!(pkg.has("/word/settings.xml"), !stored.is_empty(), "{word}");
            if !stored.is_empty() {
                let off = part(&out, "/word/settings.xml");
                assert!(!off.contains("evenAndOddHeaders"), "{off}");
            }
            let refused = run_plan(&input, &out, laws::TRACK, &format!("[{set}]")).unwrap_err();
            assert_eq!(refusal(&refused).unwrap().code, "refused_in_mode");
        }
    }
}
