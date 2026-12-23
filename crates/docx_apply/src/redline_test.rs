//! The redlines of a tracked replacement (docs/contract.md, section 3,
//! redline): what exact writes, and its laws beside auto's.
use crate::laws_replace_test::{document_markup, element};
use crate::laws_test::*;
use crate::laws_text_test::span_suite;
use crate::{Options, REJECTED};
use laws::{ModeClass, ModeSuite};
use std::collections::BTreeMap;

/// redlined is the content of paragraph 0000000A after op, a tracked
/// operation under a plan's redline, without the stamps of the plan's own
/// revisions.
fn redlined(content: &str, redline: &str, op: &str) -> String {
    let (_dir, path) = write_docx(&format!(r#"<w:p w14:paraId="0000000A">{content}</w:p>"#));
    let plan = format!(
        r#"{{"base":"{}","author":"Ann","change_mode":"track","redline":"{redline}","ops":[{op}]}}"#,
        docx_read::source_hash(&read_file(&path))
    );
    let opt = Options {
        commit: true,
        now: "2026-01-01T00:00:00Z".into(),
        view: view_opt(),
        ..Default::default()
    };
    let r = run_text(&path, &plan, opt).unwrap();
    assert_ne!(r.outcome, REJECTED, "{op}: {:?}", r.diagnostic);
    let xml = main_xml(&path).replace(r#" w:author="Ann" w:date="2026-01-01T00:00:00Z""#, "");
    let (_, content) = xml.split_once(r#"w14:paraId="0000000A">"#).unwrap();
    content.split_once("</w:p>").unwrap().0.to_string()
}

/// The exact redline strikes the whole old text and inserts the whole new
/// text, as the plan's setting or the operation's own field, which wins.
#[test]
fn exact_marks_the_whole_text() {
    let run = |t: &str| format!(r#"<w:r><w:t xml:space="preserve">{t}</w:t></w:r>"#);
    let del = |id: i64, t: &str| {
        format!(
            r#"<w:del w:id="{id}"><w:r><w:delText xml:space="preserve">{t}</w:delText></w:r></w:del>"#
        )
    };
    let ins = |id: i64, t: &str| format!(r#"<w:ins w:id="{id}">{}</w:ins>"#, run(t));
    let equation = "<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>";
    let equation = equation.replacen(
        "<m:oMath>",
        r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">"#,
        1,
    );
    let rate = run("The rate is 4.5 today.");
    for (name, content, op, want) in [
        (
            "text.replace",
            rate.clone(),
            r#"{"op":"text.replace","at":"0000000A","select":"4.5","with":"5"}"#,
            [
                run("The rate is "),
                del(1, "4.5"),
                ins(2, "5"),
                run(" today."),
            ]
            .concat(),
        ),
        (
            "text.revise, two edits side by side",
            rate.clone(),
            r#"{"op":"text.revise","at":"0000000A","edits":[{"select":"rate is","with":"rate was"},{"select":" 4.5","with":" 5"}]}"#,
            [
                run("The "),
                del(1, "rate is 4.5"),
                ins(2, "rate was 5"),
                run(" today."),
            ]
            .concat(),
        ),
        (
            "paragraph.replace",
            rate,
            r#"{"op":"paragraph.replace","at":"0000000A","html":"The rate is 5 today."}"#,
            del(1, "The rate is 4.5 today.") + &ins(2, "The rate is 5 today."),
        ),
        (
            "an equation stays",
            run("let ") + &equation + &run(" be small"),
            "{\"op\":\"text.replace\",\"at\":\"0000000A\",\"select\":\"let \u{fffc} be small\",\"with\":\"let \u{fffc} be large\"}",
            [
                del(1, "let "),
                ins(2, "let "),
                equation,
                del(3, " be small"),
                ins(4, " be large"),
            ]
            .concat(),
        ),
        (
            "another author's insertion",
            format!(
                r#"{}<w:ins w:id="7" w:author="Bob">{}</w:ins>"#,
                run("one "),
                run("two three four")
            ),
            r#"{"op":"text.replace","at":"0000000A","select":"one two three","with":"one 2 three"}"#,
            [
                del(10, "one "),
                format!(
                    r#"<w:ins w:id="7" w:author="Bob">{}</w:ins>"#,
                    del(11, "two")
                ),
                format!(
                    r#"<w:ins w:id="8" w:author="Bob">{}</w:ins>"#,
                    del(12, " three")
                ),
                ins(13, "one 2 three"),
                format!(r#"<w:ins w:id="9" w:author="Bob">{}</w:ins>"#, run(" four")),
            ]
            .concat(),
        ),
    ] {
        let own = |redline: &str| {
            format!(
                r#"{},"redline":"{redline}"}}"#,
                op.strip_suffix('}').unwrap()
            )
        };
        assert_eq!(redlined(&content, "exact", op), want, "{name}");
        assert_eq!(
            redlined(&content, "auto", &own("exact")),
            want,
            "{name}: the operation's"
        );
        let auto = redlined(&content, "auto", op);
        assert_ne!(auto, want, "{name}: the row proves nothing");
        assert_eq!(
            redlined(&content, "exact", &own("auto")),
            auto,
            "{name}: the operation's auto"
        );
    }
}

/// without_ids is a projection without the ids of revisions.
fn without_ids(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    let marks = [r#"data-revision=\""#, r#""revision:"#];
    while let Some((i, m)) = marks.iter().filter_map(|m| Some((rest.find(m)?, m))).min() {
        out += &rest[..i + m.len()];
        rest = rest[i + m.len()..].trim_start_matches(|c: char| c.is_ascii_digit() || c == '~');
    }
    out + rest
}

/// exact_laws checks one operation under both redlines on input: each keeps
/// the change-mode law (suite), both apply or both refuse alike, direct
/// mode writes the same for both, and accepting or rejecting every tracked
/// revision gives the same. op has REDLINE where its redline field goes.
fn exact_laws(input: &str, name: &str, op: &str, suite: fn(String, String) -> ModeSuite<'static>) {
    let mut found = Vec::new();
    for redline in ["auto", "exact"] {
        let plan = format!(
            "[{}]",
            op.replace("REDLINE", &format!(r#""redline":"{redline}","#))
        );
        let mut s = suite(format!("{name} {redline}"), plan.clone());
        if redline == "exact" {
            // Another author's format change on struck text stands on the
            // inserted copy too, under a revision id of its own.
            s.project = Box::new(|p| Ok(without_ids(&project_no_source(p)?)));
        }
        s.check(input);
        let dir = laws::TempDir::new();
        let file = |name: &str| dir.path().join(name).to_str().unwrap().to_string();
        let mut results = BTreeMap::new();
        for mode in [laws::TRACK, laws::DIRECT] {
            let out = file(&format!("{mode}.docx"));
            if let Err(e) = run_plan(input, &out, mode, &plan) {
                let d = refusal(&e).unwrap_or_else(|| panic!("{name} {redline} {mode}: {e}"));
                results.insert(
                    mode.to_string(),
                    format!("{} {} {}", d.code, d.path, d.message),
                );
                continue;
            }
            if mode == laws::DIRECT {
                results.insert(mode.to_string(), project(&out).unwrap());
                continue;
            }
            for accept in [true, false] {
                let settled = file(&format!("settled {accept}.docx"));
                settle_file(&out, &settled, accept).unwrap();
                results.insert(
                    format!("accept {accept}"),
                    project_no_source(&settled).unwrap(),
                );
            }
        }
        found.push(results);
    }
    assert_eq!(found[0], found[1], "{name}: {input}: auto and exact");
}

/// The laws of both redlines on the law inputs: whole paragraphs one word
/// of which changes, read's markup with a word added, and the stories.
#[test]
fn redline_laws() {
    let span = |name, ops| span_suite(name, ModeClass::AcceptAuthored, ops);
    let story = |name, ops| ModeSuite {
        guarded: Some(Box::new(|mode, e| {
            mode == laws::TRACK && refusal(e).is_some_and(|d| d.code == "refused_in_mode")
        })),
        ..joined_suite(name, ops)
    };
    let quote = |s: &str| gostd::json::to_string(s).unwrap();
    for input in law_inputs() {
        let doc = stored_ids(&input);
        let input = &doc.path;
        for (id, text) in crate::laws_text_test::plain_texts(input).iter().take(3) {
            let words: Vec<&str> = text.split_whitespace().collect();
            let [_, .., last] = words[..] else { continue };
            let edit = format!(
                r#""occurrence":1,"select":{},"with":{}"#,
                quote(text),
                quote(&text.replacen(last, "Replaced", 1))
            );
            let op = format!(r#"{{REDLINE"op":"text.replace","at":"{id}",{edit}}}"#);
            exact_laws(input, "text.replace", &op, span);
            let op = format!(r#"{{REDLINE"op":"text.revise","at":"{id}","edits":[{{{edit}}}]}}"#);
            exact_laws(input, "text.revise", &op, span);
        }
        let markup = document_markup(input);
        for id in body_paragraph_ids(input).iter().take(5) {
            let Some(m) = element(&markup, id) else {
                continue;
            };
            let (open, end) = (m.find('>').unwrap() + 1, m.rfind("</").unwrap());
            for html in [
                format!("{}New {}", &m[..open], &m[open..]),
                format!("{} <b>more</b>{}", &m[..end], &m[end..]),
            ] {
                let op = format!(
                    r#"{{REDLINE"op":"paragraph.replace","at":"{id}","html":{}}}"#,
                    quote(&html)
                );
                exact_laws(input, "paragraph.replace", &op, joined_suite);
            }
        }
        for word in ["header", "footer"] {
            let set = |redline: &str, new: &str| {
                format!(
                    r#"{{{redline}"op":"{word}.set","at":"section:1","html":"<p>First line</p><p>Some <b>{new}</b> words</p>"}}"#
                )
            };
            let src = laws::private(input);
            let old = format!("[{}]", set("", "old"));
            if run_plan(input, &src.path, laws::DIRECT, &old).is_ok() {
                exact_laws(
                    &src.path,
                    &format!("{word}.set"),
                    &set("REDLINE", "new"),
                    story,
                );
            }
        }
    }
}
