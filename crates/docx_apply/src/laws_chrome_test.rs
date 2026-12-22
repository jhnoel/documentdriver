//! The change-mode laws of header.set, footer.set, header.delete and
//! footer.delete.
use crate::laws_test::*;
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
            chrome_suite(ModeClass::AcceptAuthored, &ops).check(&input);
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
