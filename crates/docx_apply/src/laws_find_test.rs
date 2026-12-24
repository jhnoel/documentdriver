//! The law of docx find: a match without not_replaceable is one
//! text.replace takes at the match's address with the query as select, all
//! of the match replaced, after which find shows the new text there; one
//! with it is one text.replace refuses.
use crate::laws_test::*;
use docx_read::FindRequest;
use gostd::json::Value;
use std::collections::BTreeMap;

/// FOUND_WITH is what the law writes over a match.
const FOUND_WITH: &str = "Zq";

/// Found is one match: its address, text and not_replaceable.
pub(crate) struct Found {
    pub(crate) at: String,
    pub(crate) text: String,
    refused: String,
}

/// find_in lists the matches of query in the document at path.
pub(crate) fn find_in(path: &str, query: &str) -> Vec<Found> {
    let req = FindRequest {
        query: query.into(),
        ..Default::default()
    };
    let res = docx_read::find(&read_file(path), &req, &Default::default()).unwrap();
    let of = |m: &Value, key: &str| {
        let member = m.as_object().and_then(|m| m.get(key));
        member
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let list = res.value["matches"].as_array().unwrap();
    list.iter()
        .map(|m| Found {
            at: of(m, "at"),
            text: of(m, "text"),
            refused: of(m, "not_replaceable"),
        })
        .collect()
}

/// probes are the queries tried on a text: of a short one every part of up
/// to four characters, of a longer one its first and last word.
fn probes(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<String> = Vec::new();
    if chars.len() <= 12 {
        for n in 1..=4 {
            out.extend(chars.windows(n).map(|w| w.iter().collect::<String>()));
        }
    } else {
        let mut words = text.split_whitespace();
        out.extend(words.next().map(String::from));
        out.extend(words.next_back().map(String::from));
    }
    out.sort();
    out.dedup();
    out
}

/// check runs the law on the document at path and counts the matches of
/// each kind; it applies a plan to the first budget of a kind.
fn check(path: &str, budget: usize, kinds: &mut BTreeMap<String, usize>) {
    let dir = laws::TempDir::new();
    let dst = dir.file("out.docx");
    for whole in find_in(path, "") {
        for query in probes(&whole.text) {
            let hits = find_in(path, &query);
            let hit = hits
                .iter()
                .find(|m| m.at == whole.at)
                .unwrap_or_else(|| panic!("{path}: {}: {query:?} is not found", whole.at));
            assert_eq!(hit.text, whole.text, "{path}: {}", whole.at);
            let tried = kinds.entry(hit.refused.clone()).or_default();
            *tried += 1;
            if *tried > budget {
                continue;
            }
            // An equation in the match stays when with has its character.
            let objects = query.matches('\u{fffc}').collect::<String>();
            let with = format!("{FOUND_WITH}{objects}");
            let op = object(&[
                ("op", "text.replace"),
                ("at", &hit.at),
                ("select", &query),
                ("with", &with),
            ]);
            let ops = format!(r#"[{},"all":true}}]"#, op.trim_end_matches('}'));
            let done = run_plan(path, &dst, laws::TRACK, &ops);
            let name = format!("{path}: {}: {query:?} in {:?}", hit.at, hit.text);
            if hit.refused.is_empty() {
                done.unwrap_or_else(|e| panic!("{name}: {e}"));
                let want = hit.text.replace(&query, &with);
                let after = find_in(&dst, FOUND_WITH);
                let after = after.iter().find(|m| m.at == hit.at).map(|m| &m.text);
                assert_eq!(after, Some(&want), "{name}");
            } else {
                let e = done.expect_err(&format!("{name} is {}", hit.refused));
                let code = refusal(&e).map(|d| d.code).unwrap_or_default();
                assert!(
                    ["operation_failed", "unreadable_target"].contains(&&*code),
                    "{name}: {e}"
                );
            }
        }
    }
}

/// object is a JSON object of string members.
fn object(members: &[(&str, &str)]) -> String {
    let list: Vec<String> = members
        .iter()
        .map(|(k, v)| format!(r#""{k}":{}"#, gostd::json::to_string(v).unwrap()))
        .collect();
    format!("{{{}}}", list.join(","))
}

/// The law on every structure a paragraph may hold.
#[test]
fn find_says_what_replace_takes() {
    const MC: &str = r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
    let run = |s: &str| format!(r#"<w:r><w:t xml:space="preserve">{s}</w:t></w:r>"#);
    let between = |content: &str| run("ab") + content + &run("de");
    let c = run("c");
    let paragraphs = [
        run("plain"),
        run("aa") + "<w:r><w:tab/><w:t>b</w:t><w:br/></w:r>" + &run("b"),
        between(&format!(
            "<w:r><w:ruby><w:rt>{c}</w:rt><w:rubyBase>{c}</w:rubyBase></w:ruby></w:r>"
        )),
        between(&format!(r#"<w:fldSimple w:instr="PAGE">{c}</w:fldSimple>"#)),
        between(&format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{c}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#
        )),
        between(&format!(
            "<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>",
            run("cc")
        )),
        between(&format!(
            r#"<w:bookmarkStart w:id="7" w:name="b"/>{c}<w:bookmarkEnd w:id="7"/>"#
        )),
        between(&format!(r#"<w:bdo w:val="rtl">{c}</w:bdo>"#)),
        between(&format!(r#"<w:hyperlink w:anchor="b">{c}</w:hyperlink>"#)),
        between(&format!(r#"<w:ins w:id="1" w:author="Bob">{c}</w:ins>"#)),
        between(r#"<w:del w:id="2" w:author="Bob"><w:r><w:delText>c</w:delText></w:r></w:del>"#),
        between(
            r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath>"#,
        ),
        between(r#"<w:r><w:drawing/></w:r>"#),
        between(r#"<w:r><w:footnoteReference w:id="2"/></w:r>"#),
        between(&format!(
            r#"<mc:AlternateContent {MC}><mc:Choice Requires="w14">{}</mc:Choice><mc:Fallback>{c}</mc:Fallback></mc:AlternateContent>"#,
            run("cc")
        )),
        between(&format!(r#"<x:odd xmlns:x="urn:x">{}</x:odd>"#, run("cc"))),
        between("<w:t>c</w:t>"),
        between("<w:r><w:t>c<![CDATA[\r]]>c</w:t></w:r>"),
        "<w:r><w:t>ab</w:t><w:rPr><w:b/></w:rPr><w:t>c</w:t></w:r>".to_string(),
    ];
    let body: String = (1..)
        .zip(&paragraphs)
        .map(|(i, p)| format!(r#"<w:p w14:paraId="{i:08X}">{p}</w:p>"#))
        .collect();
    let doc = write_docx(&body);
    let mut kinds = BTreeMap::new();
    check(&doc.1, usize::MAX, &mut kinds);
    // Each value the table has for docx; a comment is in the fixtures.
    let table = plan::NOT_REPLACEABLE.iter();
    let docx = table.filter(|r| r.formats.contains(&"docx") && r.why != plan::refused::COMMENT);
    let mut want: Vec<&str> = docx.map(|r| r.why).chain([""]).collect();
    want.sort_unstable();
    let named: Vec<&str> = kinds.keys().map(String::as_str).collect();
    assert_eq!(named, want, "{kinds:?}");
}

/// The law on the fixtures, as other programs store them.
#[test]
fn find_law_on_fixtures() {
    let mut kinds = BTreeMap::new();
    for input in law_inputs() {
        check(&stored_ids(&input).path, 20, &mut kinds);
    }
    for kind in ["", "alternate_content", "comment", "field"] {
        assert!(kinds.contains_key(kind), "{kinds:?}");
    }
}
