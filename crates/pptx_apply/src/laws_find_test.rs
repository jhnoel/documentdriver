//! The law of pptx find: a match without not_replaceable is one text.replace
//! takes at the match's address with the query as select, after which find
//! shows the new text there; one with it is one text.replace refuses.
use crate::deck_test::{all, cell, deck as deck_of, grid, notes, row, shape, slide, table_frame};
use crate::laws_slide_test::slide_fixtures;
use crate::laws_test::*;
use laws::TempDir;
use plan::refused::SPEAKER_NOTES;
use pptx_model::{FindRequest, FindResult, Match};
use pptx_ops_text as text_ops;
use std::collections::BTreeMap;

/// FOUND_WITH is what the law writes over a match.
const FOUND_WITH: &str = "Zq\u{e9}";

/// find_deck runs pptx find on the deck at path.
fn find_deck(path: &str, query: &str, ignore_case: bool, limit: i64) -> FindResult {
    let (_open, d) = open_read(path).unwrap();
    d.find(
        "",
        &FindRequest {
            query: query.into(),
            ignore_case,
            limit,
        },
    )
}

/// match_at is the match at an address.
fn match_at(res: &FindResult, at: &str) -> Option<Match> {
    res.matches.iter().find(|m| m.at == at).cloned()
}

/// probes are the queries tried on a text: its first and its last word, and
/// for a text of several lines the two characters around its first line end.
fn probes(s: &str) -> Vec<String> {
    let words: Vec<&str> = s
        .split(|c| c <= ' ' || c == '\u{fffc}' || c == '\u{fffd}')
        .filter(|w| !w.is_empty())
        .collect();
    let mut out = Vec::new();
    if let (Some(first), Some(last)) = (words.first(), words.last()) {
        out.extend([first.to_string(), last.to_string()]);
    }
    if let Some((a, b)) = s.split_once('\n')
        && let (Some(a), Some(b)) = (a.chars().last(), b.chars().next())
    {
        out.push(format!("{a}\n{b}"));
    }
    out.dedup();
    out
}

/// deck runs the find law on the deck at path, with budget matches of each
/// kind.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let mut c = Counts::default();
    let mut tried: BTreeMap<String, usize> = BTreeMap::new();
    let dir = TempDir::new();
    let dst = dir.file("out.pptx");
    let whole = find_deck(path, "", false, 0);
    let (all, left_out) = (whole.matches, whole.notes);
    let (noted, texts): (Vec<_>, Vec<_>) = all
        .into_iter()
        .partition(|m| m.not_replaceable == SPEAKER_NOTES);
    c.add(format!("find {SPEAKER_NOTES}"), noted.len());
    // An object's text in read is the one find gives.
    let found: BTreeMap<&str, &str> = texts.iter().map(|m| (&*m.at, &*m.text)).collect();
    let (_open, d) = open_read(path).unwrap();
    for part in &d.slides {
        // A slide read refuses is damaged: find leaves it out with a note.
        let Ok(s) = d.read_slide(part) else {
            let name = short_name_of(part);
            let noted = left_out.iter().any(|n| n.at == name);
            assert!(
                noted,
                "{path}: {name} is not read, and find has no note of it"
            );
            c.add("find unread slides", 1);
            continue;
        };
        for o in view_objects(&s, "").unwrap() {
            let at = text(&o, "id");
            let want = found.get(at.as_str()).copied().unwrap_or_default();
            assert_eq!(text(&o, "text"), want, "{path}: {at}");
        }
    }
    for m in texts.iter().take(40 * budget) {
        for q in probes(&m.text) {
            let hit = match_at(&find_deck(path, &q, false, 0), &m.at)
                .unwrap_or_else(|| panic!("{path}: {}: {q:?} is not found", m.at));
            assert_eq!(hit.text, m.text, "{path}: {}", m.at);
            let replaceable = hit.not_replaceable.is_empty();
            let kind = if replaceable {
                "replaced".to_string()
            } else {
                hit.not_replaceable
            };
            let n = tried.entry(kind.clone()).or_default();
            *n += 1;
            if *n > budget {
                continue;
            }
            let fields = [
                ("select", q.as_str().into()),
                ("with", FOUND_WITH.into()),
                ("all", raw("true")),
            ];
            let done = apply_plan(path, &dst, &[op("text.replace", &m.at, &fields)]);
            if replaceable {
                done.unwrap_or_else(|e| panic!("{path}: {}: {q:?}: {e}", m.at));
                let after = match_at(&find_deck(&dst, FOUND_WITH, false, 0), &m.at);
                assert_eq!(
                    after.map(|m| m.text),
                    Some(m.text.replace(&q, FOUND_WITH)),
                    "{path}: {} after replacing {q:?}",
                    m.at
                );
            } else {
                let e = done.expect_err(&format!("{path}: {}: {q:?} is {kind}", m.at));
                assert!(
                    e.is(&text_ops::err_crossing()) || e.is(&text_ops::err_no_match()),
                    "{path}: {}: {q:?} is {kind}: {e}",
                    m.at
                );
            }
            c.add(format!("find {kind}"), 1);
        }
    }
    let (few, noted) = (texts.iter().take(budget), noted.iter().take(budget));
    for m in few.chain(noted) {
        // A text of nothing but line ends has no word to look for.
        if let Some(q) = probes(&m.text).first().filter(|q| !q.contains('\n')) {
            whole_deck(path, &dst, q, &mut c);
        }
    }
    c
}

/// whole_deck is the law of text.replace at "document": every text find
/// gives for the query shows the new text and no other text changed, or,
/// where one of them cannot be replaced, the plan is refused.
fn whole_deck(path: &str, dst: &str, q: &str, c: &mut Counts) {
    let fields = [
        ("select", q.into()),
        ("with", FOUND_WITH.into()),
        ("all", raw("true")),
    ];
    let hits = find_deck(path, q, false, 0).matches;
    let stuck = |m: &Match| !["", SPEAKER_NOTES].contains(&&*m.not_replaceable);
    match apply_plan(path, dst, &[op("text.replace", "document", &fields)]) {
        Ok(()) => {
            assert!(!hits.iter().any(stuck), "{path}: {q:?} is replaced");
            let texts = |path| find_deck(path, "", false, 0).matches.into_iter();
            let shown = |m: Match| (m.at, m.text);
            let want: Vec<_> = texts(path)
                .map(|m| (m.at, m.text.replace(q, FOUND_WITH)))
                .collect();
            let got: Vec<_> = texts(dst).map(shown).collect();
            assert_eq!(got, want, "{path}: {q:?} over the document");
            c.add("find replaced over the document", 1);
        }
        Err(e) => {
            // A field in speaker notes is not marked: find says only that
            // they are notes.
            let noted = |m: &Match| m.not_replaceable == SPEAKER_NOTES;
            let known = hits.iter().any(|m| stuck(m) || noted(m));
            assert!(
                known && e.is(&text_ops::err_crossing()),
                "{path}: {q:?}: {e}"
            );
            c.add("find refused over the document", 1);
        }
    }
}

/// find_slide holds a text of every kind find marks.
fn find_slide() -> String {
    let run = |s: &str| format!("<a:r><a:t>{s}</a:t></a:r>");
    let field = r#"<a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum"><a:t>42</a:t></a:fld>"#;
    let math = r#"<a14:m xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>secret</m:t></m:r></m:oMath></a14:m>"#;
    let mc = format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
        run("inside")
    );
    let text = |id, paras: String| {
        let whole = shape(id, "@");
        let (i, j) = (
            whole.find("<a:p>").unwrap(),
            whole.find("</p:txBody>").unwrap(),
        );
        format!("{}{paras}{}", &whole[..i], &whole[j..])
    };
    let lines = format!(
        "<a:p>{}{}{field}</a:p><a:p>{}<a:br/>{}</a:p>",
        run("Stra"),
        run("\u{df}e Page "),
        run("next"),
        run("line")
    );
    let cells = row(&[cell("", "Region"), cell("", "PAGE total")]);
    slide(&[
        text(2, lines),
        text(
            3,
            format!("<a:p>{}{math}{}</a:p>", run("Area "), run(" today")),
        ),
        text(
            4,
            format!("<a:p>{}{mc}{}</a:p>", run("Out "), run(" again")),
        ),
        table_frame(5, &(grid(2) + &cells)),
    ])
}

/// What find reports for each kind of text, and its order.
#[test]
fn find_kinds() {
    let path = deck_of(&find_slide());
    let first = "Stra\u{df}e Page 42\nnext\nline";
    let area = "Area \u{fffc} today";
    let cases: [(&str, bool, &[(&str, &str, &str)]); 12] = [
        ("Stra\u{df}e", false, &[("s2", first, "")]),
        ("Page", false, &[("s2", first, "")]),
        (
            "page",
            true,
            &[("s2", first, ""), ("s5/row:1/cell:2", "PAGE total", "")],
        ),
        ("page 4", true, &[("s2", first, "field")]),
        ("42\nn", false, &[("s2", first, "field")]),
        ("\nn", false, &[("s2", first, "paragraph_break")]),
        ("next\nline", false, &[("s2", first, "line_break")]),
        ("Area \u{fffc}", false, &[("s3", area, "equation")]),
        ("today", false, &[("s3", area, "")]),
        (
            "inside",
            false,
            &[("s4", "Out inside again", "alternate_content")],
        ),
        ("secret", false, &[]),
        ("pages", false, &[]),
    ];
    for (query, ignore_case, want) in cases {
        let res = find_deck(&path, query, ignore_case, 0);
        let want: Vec<Match> = want
            .iter()
            .map(|(id, text, why)| Match {
                at: format!("slide1/{id}"),
                text: text.to_string(),
                not_replaceable: why.to_string(),
            })
            .collect();
        assert_eq!(res.matches, want, "{query:?}");
        assert_eq!(res.notes, [], "{query:?}");
    }
    let cut = find_deck(&path, "", false, 2);
    assert_eq!(cut.matches.len(), 2);
    assert_eq!(cut.truncated.unwrap().after, "slide1/s3");
    let whole = find_deck(&path, "", false, 5);
    assert_eq!((whole.matches.len(), whole.truncated), (5, None));
}

/// The find law on every fixture deck.
#[test]
fn find_laws() {
    let mut c = Counts::default();
    let more = [notes(), deck_of(&find_slide())];
    let paths = all().into_iter().map(|(_, path)| path);
    for path in paths.chain(slide_fixtures()).chain(more) {
        c.merge(deck(&path, 1000));
    }
    c.want(&[
        "find replaced",
        "find replaced over the document",
        "find speaker_notes",
        "find field",
        "find line_break",
        "find paragraph_break",
    ]);
}

/// replaced applies one text.replace at "document" and returns what the
/// result says changed.
fn replaced(path: &str, dst: &str, fields: &str) -> gostd::Result<Vec<String>> {
    let plan = format!(r#"{{"ops":[{{"op":"text.replace","at":"document",{fields}}}]}}"#);
    let opt = crate::Options {
        out: dst.into(),
        changed_ids: true,
        ..Default::default()
    };
    let done = crate::run(path, plan.as_bytes(), &opt)?;
    let text = |m: &gostd::json::RawMessage| String::from_utf8_lossy(&m.0).replace('"', "");
    Ok(done.result.changed.iter().map(text).collect())
}

/// Matches are counted through the deck in find's order, for occurrence, all
/// and the refusal of several; changed names each text's unit once.
#[test]
fn document_replace_counts() {
    let dir = TempDir::new();
    let dst = dir.file("out.pptx");
    let cells = row(&[cell("", "red red"), cell("", "blue red")]);
    let path = deck_of(&slide(&[
        shape(2, "red"),
        table_frame(5, &(grid(2) + &cells)),
        shape(3, "blue"),
    ]));
    let texts = || -> Vec<String> {
        let res = find_deck(&dst, "", false, 0);
        res.matches.into_iter().map(|m| m.text).collect()
    };
    let red = r#""select":"red","with":"x""#;
    let all = replaced(&path, &dst, &format!(r#"{red},"all":true"#)).unwrap();
    assert_eq!(all, ["slide1/s2", "slide1/s5"]);
    assert_eq!(texts(), ["x", "x x", "blue x", "blue"]);
    for (n, changed, want) in [
        (1, "slide1/s2", ["x", "red red", "blue red", "blue"]),
        (3, "slide1/s5", ["red", "red x", "blue red", "blue"]),
        (4, "slide1/s5", ["red", "red red", "blue x", "blue"]),
    ] {
        let got = replaced(&path, &dst, &format!(r#"{red},"occurrence":{n}"#)).unwrap();
        assert_eq!(
            (got, texts()),
            (vec![changed.to_string()], want.map(String::from).to_vec())
        );
    }
    for (fields, code, at) in [
        (red, "ambiguous", "ops[0].select"),
        (
            r#""select":"red","with":"x","occurrence":5"#,
            "not_found",
            "ops[0].occurrence",
        ),
        (
            r#""select":"green","with":"x","all":true"#,
            "not_found",
            "ops[0].select",
        ),
    ] {
        let err = replaced(&path, &dst, fields).unwrap_err();
        let found = err.with_as(|e: &cli::Error| (e.code.to_string(), e.path.clone()));
        assert_eq!(found, Some((code.into(), at.into())), "{fields}: {err}");
    }
}

/// One match that cannot be replaced refuses the whole plan, at select.
#[test]
fn document_replace_refused() {
    let dir = TempDir::new();
    let (dst, path) = (dir.file("out.pptx"), deck_of(&find_slide()));
    let err = replaced(&path, &dst, r#""select":"42","with":"x""#).unwrap_err();
    assert!(err.is(&text_ops::err_crossing()), "{err}");
    assert!(
        err.to_string().contains("ops[0].select: slide1/s2: "),
        "{err}"
    );
    assert!(!std::path::Path::new(&dst).exists());
}

/// Speaker notes are searched too, and their slide is what changed.
#[test]
fn document_replace_notes() {
    let dir = TempDir::new();
    let (dst, path) = (dir.file("out.pptx"), notes());
    let noted = find_deck(&path, "", false, 0).matches;
    let m = noted
        .iter()
        .find(|m| m.not_replaceable == SPEAKER_NOTES)
        .unwrap();
    let fields = format!(
        r#""select":{},"with":"new notes""#,
        gostd::json::to_string(&probes(&m.text)[0]).unwrap()
    );
    let changed = replaced(&path, &dst, &fields).unwrap();
    assert_eq!(changed, [&*m.at]);
    let after = find_deck(&dst, "new notes", false, 0).matches;
    assert_eq!(after.iter().map(|m| &*m.at).collect::<Vec<_>>(), [&*m.at]);
}

/// A deck a plan adds a slide to is searched with that slide.
#[test]
fn document_replace_made_slide() {
    let dir = TempDir::new();
    let (dst, path) = (dir.file("out.pptx"), deck_of(&slide(&[shape(2, "red")])));
    let all = [
        ("select", "red".into()),
        ("with", "x".into()),
        ("all", raw("true")),
    ];
    let ops = [
        op("slide.duplicate", "slide1", &[]),
        op("text.replace", "document", &all),
    ];
    let plan = format!(r#"{{"ops":[{}]}}"#, ops.join(","));
    let opt = crate::Options {
        out: dst.clone(),
        ..Default::default()
    };
    crate::run(&path, plan.as_bytes(), &opt).unwrap();
    assert_eq!(find_deck(&dst, "x", false, 0).matches.len(), 2);
    assert_eq!(find_deck(&dst, "red", false, 0).matches.len(), 0);
}
