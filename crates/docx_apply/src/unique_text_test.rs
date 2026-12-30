//! Text operations that name no paragraph, and the refusals of a plan that
//! come together.
use crate::laws_test::{main_xml, read_file, run_plan, run_text, write_docx};
use crate::*;
use laws::{DIRECT, TRACK};

/// BODY says alpha once, and beta three times in two paragraphs.
const BODY: &str = concat!(
    r#"<w:p w14:paraId="0000000A"><w:r><w:t>alpha beta and beta</w:t></w:r></w:p>"#,
    r#"<w:p w14:paraId="0000000B"><w:r><w:t>one more beta here</w:t></w:r></w:p>"#,
);

/// refused are the refusals of ops on a document of body, first to last.
fn refused(body: &str, ops: &str) -> Vec<Diagnostic> {
    let (_dir, path) = write_docx(body);
    let base = docx_read::source_hash(&read_file(&path));
    let text = format!(r#"{{"base":"{base}","author":"A","change_mode":"track","ops":{ops}}}"#);
    let r = run_text(&path, &text, Options::default()).unwrap();
    assert_eq!(r.outcome, REJECTED, "{ops}");
    let first = r.diagnostic.into_iter();
    first.chain(r.more).collect()
}

/// An operation without at does what it does at the paragraph that has the
/// text.
#[test]
fn the_one_place_is_found() {
    let (_dir, src) = write_docx(BODY);
    let run = |mode, op: &str| {
        let dst = format!("{src}.out.docx");
        run_plan(&src, &dst, mode, &format!("[{op}]")).unwrap_or_else(|e| panic!("{op}: {e}"));
        main_xml(&dst)
    };
    for (op, at) in [
        (
            r#""op":"text.replace","select":"alpha","with":"x""#,
            "0000000A",
        ),
        (
            r#""op":"text.insert","select":"more","position":"after","with":"x""#,
            "0000000B",
        ),
        (
            r#""op":"text.format","select":"one","bold":true"#,
            "0000000B",
        ),
        (
            r#""op":"comment.add","select":"here","text":"x""#,
            "0000000B",
        ),
    ] {
        for mode in [DIRECT, TRACK] {
            let without = run(mode, &format!("{{{op}}}"));
            assert_eq!(
                without,
                run(mode, &format!(r#"{{"at":"{at}",{op}}}"#)),
                "{op}"
            );
        }
    }
    // An occurrence counts through the document.
    let third = r#""op":"text.format","select":"beta","bold":true"#;
    assert_eq!(
        run(DIRECT, &format!(r#"{{{third},"occurrence":3}}"#)),
        run(DIRECT, &format!(r#"{{{third},"at":"0000000B"}}"#)),
    );
}

#[test]
fn several_places_are_listed() {
    for op in [
        r#""op":"text.replace","with":"x""#,
        r#""op":"text.insert","position":"after","with":"x""#,
        r#""op":"text.format","bold":true"#,
        r#""op":"comment.add","text":"x""#,
    ] {
        let d = &refused(BODY, &format!(r#"[{{{op},"select":"beta"}}]"#))[0];
        assert_eq!(
            (d.code.as_str(), d.path.as_str()),
            ("ambiguous", "ops[0].select")
        );
        assert_eq!(d.matches, 3);
        assert_eq!(
            d.detail,
            "1: 0000000A alpha beta and beta\n2: 0000000A alpha beta and beta\n3: 0000000B one more beta here"
        );
    }
    let long = format!("{}beta{}", "a".repeat(99), "\t".repeat(99));
    let body = format!(r#"<w:p w14:paraId="0000000A"><w:r><w:t>{long}</w:t></w:r></w:p>"#);
    let d = &refused(
        &body.repeat(60),
        r#"[{"op":"text.replace","select":"beta","with":"x"}]"#,
    )[0];
    let lines: Vec<_> = d.detail.lines().collect();
    assert_eq!((lines.len(), lines[50]), (51, "and 10 more"));
    let around = format!("\u{2026}{}beta{}\u{2026}", "a".repeat(30), " ".repeat(30));
    assert_eq!(lines[1], format!("2: 0000000A~2 {around}"));
}

#[test]
fn every_lookup_that_fails_is_reported() {
    let paths = |ops: &str| -> Vec<String> {
        let all = refused(BODY, ops).into_iter();
        all.map(|d| format!("{} {}", d.code, d.path)).collect()
    };
    assert_eq!(
        paths(
            r#"[{"op":"text.replace","select":"beta","with":"x"},
            {"op":"text.replace","select":"alpha","with":"y"},
            {"op":"text.replace","select":"alpha","with":"z"},
            {"op":"paragraph.delete","at":"0000000F"}]"#
        ),
        [
            "ambiguous ops[0].select",
            "not_found ops[2].select",
            "not_found ops[3].at"
        ]
    );
    // What a refused operation would have made is missing for that reason
    // alone, and so is what is made from it.
    assert_eq!(
        paths(
            r#"[{"op":"paragraph.insert","at":"0000000F","position":"after","html":"x","as":"p"},
            {"op":"paragraph.insert","at":"$p","position":"after","html":"x","as":"q"},
            {"op":"text.replace","at":"$q","select":"x","with":"y"},
            {"op":"text.replace","select":"none","with":"y"}]"#
        ),
        ["not_found ops[0].at", "not_found ops[3].select"]
    );
    // Another refusal may leave the working copy half changed.
    assert_eq!(
        paths(
            r#"[{"op":"text.replace","select":"none","with":"y"},
            {"op":"comment.delete","at":"comment:1"},
            {"op":"cell.merge","at":"table:1/row:1/cell:1","row_span":1,"column_span":2}]"#
        )[..2],
        ["not_found ops[0].select", "not_found ops[1].at"]
    );
}

/// An operation is passed over only when an address of it is the name of
/// something a refused operation would have made: not when its text has the
/// name, nor when its address is a longer name.
#[test]
fn only_an_address_names_what_was_not_made() {
    let after = |op: &str| -> Vec<String> {
        let ops = format!(
            r#"[{{"op":"paragraph.insert","at":"0000000F","position":"after","html":"x","as":"p"}},{op}]"#
        );
        let all = refused(BODY, &ops).into_iter().skip(1);
        all.map(|d| format!("{} {}", d.code, d.path)).collect()
    };
    for with in ["costs $price", "$p", "$p/paragraph:2"] {
        let op = format!(r#"{{"op":"text.replace","select":"none","with":"{with}"}}"#);
        assert_eq!(after(&op), ["not_found ops[1].select"], "{with}");
    }
    assert_eq!(
        after(r#"{"op":"paragraph.delete","at":"$pq"}"#),
        ["not_found ops[1].at"]
    );
    for op in [
        r#"{"op":"paragraph.delete","at":"$p"}"#,
        r#"{"op":"paragraph.delete","at":["0000000A","$p/paragraph:2"]}"#,
        r#"{"op":"row.delete","at":"$p/row:1"}"#,
        r#"{"op":"equation.delete","at":"$p/equation:1"}"#,
        r#"{"op":"section.set_first_page","at":"section:$p","enabled":true}"#,
        r#"{"op":"comment.add","at":"0000000A","to":"$p","text":"t"}"#,
    ] {
        assert_eq!(after(op), [""; 0], "{op}");
    }
}

/// A refusal of another kind after a lookup that failed waits for the next
/// run (docs/contract.md, How many errors), and ends this one.
#[test]
fn another_refusal_waits_for_the_next_run() {
    let even = r#"{"op":"header.set","at":"section:1","kind":"even","html":"<p>x</p>"}"#;
    let none = r#"{"op":"text.replace","select":"none","with":"y"}"#;
    let codes = |ops: &str| -> Vec<String> {
        let all = refused(BODY, ops).into_iter();
        all.map(|d| format!("{} {}", d.code, d.path)).collect()
    };
    assert_eq!(
        codes(&format!("[{none},{even},{none}]")),
        ["not_found ops[0].select"]
    );
    assert_eq!(
        codes(&format!("[{even},{none}]")),
        ["refused_in_mode ops[0].kind"]
    );
}
