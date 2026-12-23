//! The laws of text.replace, text.revise, text.insert and text.format: the
//! change-mode law per plan, and the five value laws where a value reads
//! back.
use crate::laws_test::*;
use docx_model as model;
use docx_model::View;
use gostd::Result;
use gostd::strings::fields_seq;
use laws::{ModeClass, ModeSuite, Report, Suite, Target};
use ooxml_tree::Node;
use std::collections::HashMap;

/// span_suite is the change-mode law of one span plan; the direct-mode
/// guard (a selection overlapping a tracked change or a comment range)
/// refuses in direct mode only.
pub(crate) fn span_suite<'a>(
    name: impl Into<String>,
    class: ModeClass,
    ops: impl Into<String>,
) -> ModeSuite<'a> {
    ModeSuite {
        guarded: Some(Box::new(|mode, e| {
            mode == laws::DIRECT
                && refusal(e).is_some_and(|d| d.message.contains("untracked replacement requires"))
        })),
        project: Box::new(project_no_source),
        ..mode_suite(name, class, ops)
    }
}

/// check_spans runs the change-mode law of each named plan on input.
fn check_spans(op: &str, input: &str, plans: &[(&str, String)]) {
    for (name, ops) in plans {
        span_suite(format!("{op} {name}"), ModeClass::AcceptAuthored, ops).check(input);
    }
}

/// opaque reports whether paragraph p holds structures a span operation
/// may not cross (comments, fields, notes, drawings, content controls) or
/// content the model does not know.
fn opaque(p: Node) -> bool {
    docx_span::blocker(&[p]).is_some() || !docx_span::unknown(&[p]).is_empty()
}

/// Plain is a body paragraph a value law may rewrite: its text is
/// non-empty and holds no object, and it has no revision, comment, field,
/// content control or unknown content.
struct Plain {
    id: String,
    node: Node,
    text: String,
}

/// plain_paragraphs lists the body's plain paragraphs (in tables too). A
/// document whose paragraph ids need repair is an error: saving stores
/// them, the one change outside the target that a write makes.
fn plain_paragraphs(path: &str) -> Result<Vec<Plain>> {
    let d = model::open_document(&read_file(path))?;
    let index = d.para_ids();
    if !index.repaired.is_empty() {
        return Err(gostd::errorf!("paragraph ids need repair"));
    }
    let plain = |p: model::Paragraph| {
        let (node, text) = (p.node, model::paragraph_text(p.node, View::Current));
        let same = [View::All, View::Baseline]
            .iter()
            .all(|&v| model::paragraph_text(node, v) == text);
        let rewritable =
            !text.is_empty() && !text.contains(['<', '\u{fffc}']) && same && !opaque(node);
        rewritable.then_some(Plain {
            id: index.ids.get(&node)?.id.clone(),
            node,
            text,
        })
    };
    Ok(d.xml.paragraphs().into_iter().filter_map(plain).collect())
}

/// plain_texts are the addresses and texts of the body's plain paragraphs,
/// none when an id needs repair.
pub(crate) fn plain_texts(path: &str) -> Vec<(String, String)> {
    let all = plain_paragraphs(path).unwrap_or_default();
    all.into_iter().map(|p| (p.id, p.text)).collect()
}

/// Paragraphs are paragraph addresses with a text.
type Paragraphs = Vec<(Target, String)>;

/// body_texts are the texts of the body's plain paragraphs, as values of
/// word/document.xml.
fn body_texts(path: &str) -> Result<Paragraphs> {
    Ok(plain_paragraphs(path)?
        .into_iter()
        .map(|p| (body_target(p.id), p.text))
        .collect())
}

/// body_target is the target addr in the body.
fn body_target(addr: String) -> Target {
    Target {
        part: "word/document.xml".into(),
        addr,
    }
}

/// final_texts replaces each value with its paragraph's text after
/// accepting every revision: what a tracked replacement reads back as.
fn final_texts(path: &str, vals: Paragraphs) -> Result<Paragraphs> {
    let d = model::open_document(&read_file(path))?;
    let index = d.para_ids();
    let by_id: HashMap<&str, String> = d
        .xml
        .paragraphs()
        .iter()
        .filter_map(|p| {
            Some((
                &*index.ids.get(&p.node)?.id,
                model::paragraph_text(p.node, View::Current),
            ))
        })
        .collect();
    Ok(vals
        .into_iter()
        .map(|(t, _)| (t.clone(), by_id.get(&*t.addr).cloned().unwrap_or_default()))
        .collect())
}

/// owns_paragraph reports whether unit e is the paragraph id (or one with
/// no stored id).
fn owns_paragraph(id: &str, e: Node) -> bool {
    model::is_w(e, "p") && model::attr(e, "paraId").is_none_or(|v| v.eq_ignore_ascii_case(id))
}

/// quote is s as a JSON string.
fn quote(s: &str) -> String {
    gostd::json::to_string(s).expect("a string encodes")
}

/// text_replace_suite is text.replace's value suite over the paragraphs
/// read lists: a paragraph's final text, set by replacing the whole text
/// (select is the text as it stands when the operation runs, earlier ones
/// of the plan included). An operation is an address and a text; no
/// address is the failing one. In track mode read lists body paragraphs
/// only, since final_texts reads the body.
pub(crate) fn text_replace_suite(
    mode: &'static str,
    read: fn(&str) -> Result<Paragraphs>,
) -> Suite<'static, String, (String, String)> {
    Suite {
        name: format!("text.replace {mode}"),
        read: Box::new(move |path| {
            if mode == laws::TRACK {
                final_texts(path, read(path)?)
            } else {
                read(path)
            }
        }),
        show: Box::new(String::clone),
        set: Box::new(|t, v| (t.addr.clone(), v.clone())),
        vary: Box::new(|rng, _, cur| {
            let words: Vec<&str> = fields_seq(cur).collect();
            if words.is_empty() {
                return format!("{cur} varied");
            }
            let word = words[rng.int_n(words.len() as i64) as usize];
            cur.replacen(word, &format!("{word}-v"), 1)
        }),
        apply: Box::new(move |src, dst, ops| {
            let mut cur: HashMap<String, String> =
                read(src)?.into_iter().map(|(t, v)| (t.addr, v)).collect();
            let plan = ops.iter().map(|(at, text)| {
                if at.is_empty() {
                    return r#"{"op":"text.replace","at":"0FFFFFF0","select":"x","with":"y"}"#
                        .to_string();
                }
                let select = cur.insert(at.clone(), text.clone()).unwrap_or_default();
                format!(
                    r#"{{"op":"text.replace","at":"{at}","select":{},"with":{}}}"#,
                    quote(&select),
                    quote(text)
                )
            });
            let plan: Vec<String> = plan.collect();
            run_plan(src, dst, mode, &format!("[{}]", plan.join(",")))
        }),
        refused: Box::new(|e| refusal(e).is_some()),
        units: docx_edit::units(),
        owns: Box::new(|t, e| owns_paragraph(&t.addr, e)),
        fail: Box::new(Default::default),
        undo: None,
        sticky: None,
        budget: 6,
    }
}

/// repeated_word returns a word of at least two letters that occurs more
/// than once in the text of a plain paragraph, after the paragraph's
/// address.
fn repeated_word(path: &str) -> Option<(String, String)> {
    plain_paragraphs(path).ok()?.into_iter().find_map(|p| {
        let word = fields_seq(&p.text)
            .find(|w| {
                w.len() >= 2 && p.text.matches(w).count() > 1 && !w.contains(['<', '"', '\\'])
            })?
            .to_string();
        Some((p.id, word))
    })
}

/// exercised fails unless the reports of the inputs show want targets,
/// every document read and identity plan applied, 13 values read back,
/// none refused, and 6 pairs compared.
fn exercised(reports: &[Report], want: usize) {
    let sum = |f: fn(&Report) -> usize| reports.iter().map(f).sum::<usize>();
    let got = [
        sum(|r| r.unreadable),
        sum(|r| r.targets),
        sum(|r| r.identity_plans),
        sum(|r| r.inverse_ok),
        sum(|r| r.inverse_refused),
        sum(|r| r.sequence_pairs),
    ];
    assert_eq!(got, [0, want, 3, 13, 0, 6], "{reports:?}");
}

/// The value laws (direct mode), and the change-mode law: a unique word
/// replaced, deleted and turned into more, and every match of a repeated
/// word.
#[test]
fn text_replace_laws() {
    let mut reports = Vec::new();
    for (seed, input) in (0..).zip(law_inputs()) {
        let doc = stored_ids(&input);
        let input = doc.path.clone();
        reports.push(text_replace_suite(laws::DIRECT, body_texts).check(&input, seed));
        let Some((id, word)) = unique_word(&input) else {
            continue;
        };
        let replace = |id: &str, select: &str, with: &str, all: &str| {
            format!(
                r#"[{{"op":"text.replace","at":"{id}","select":"{select}","with":"{with}"{all}}}]"#
            )
        };
        let mut plans = vec![
            ("unique word", replace(&id, &word, "Replaced", "")),
            ("delete word", replace(&id, &word, "", "")),
            (
                "two words",
                replace(&id, &word, &format!("{word} and more"), ""),
            ),
        ];
        plans.extend(
            repeated_word(&input).map(|(id, w)| ("all", replace(&id, &w, "ALL", r#","all":true"#))),
        );
        check_spans("text.replace", &input, &plans);
    }
    exercised(&reports, 34);
}

/// Two edits in one paragraph, every match of a repeated word in the whole
/// document, and one inside a within span.
#[test]
fn text_revise_laws() {
    for input in law_inputs() {
        let doc = stored_ids(&input);
        let input = doc.path.clone();
        let mut plans = Vec::new();
        if let Some((id, w)) = repeated_word(&input) {
            let upper = gostd::strings::to_upper(&w);
            plans.push(("document all", format!(r#"[{{"op":"text.revise","all":true,"edits":[{{"select":"{w}","with":"{upper}x","all":true}}]}}]"#)));
            plans.push(("within", format!(r#"[{{"op":"text.revise","at":"{id}","within":"{w}","occurrence":1,"edits":[{{"select":"{w}","with":"W"}}]}}]"#)));
        }
        let two = plain_paragraphs(&input).unwrap().into_iter().find_map(|p| {
            let words: Vec<&str> = fields_seq(&p.text).collect();
            let [first, _, .., last] = words[..] else { return None };
            let once = |w: &str| p.text.matches(w).count() == 1;
            let fits = once(first) && once(last) && first != last && !p.text.contains(['"', '\\']);
            fits.then(|| format!(r#"[{{"op":"text.revise","at":"{}","edits":[{{"select":"{first}","with":"First"}},{{"select":"{last}","with":"last."}}]}}]"#, p.id))
        });
        plans.extend(two.map(|ops| ("two edits", ops)));
        check_spans("text.revise", &input, &plans);
    }
}

/// Before and after a word, and at the start and end of a paragraph.
#[test]
fn text_insert_laws() {
    for input in law_inputs() {
        let doc = stored_ids(&input);
        let input = doc.path.clone();
        let Some((id, word)) = unique_word(&input) else {
            continue;
        };
        let op = |position: &str, select: &str, with: &str| {
            format!(
                r#"{{"op":"text.insert","at":"{id}"{select},"position":"{position}","with":"{with}"}}"#
            )
        };
        let select = format!(r#","select":"{word}""#);
        let plans = [
            ("before", format!("[{}]", op("before", &select, "new "))),
            (
                "after",
                format!("[{}]", op("after", &select, r", inserted\tthere")),
            ),
            ("start", format!("[{}]", op("before", "", "Start: "))),
            ("end", format!("[{}]", op("after", "", r" (end)\nline"))),
            (
                "twice",
                format!("[{},{}]", op("after", "", " one"), op("after", "", " two")),
            ),
        ];
        check_spans("text.insert", &input, &plans);
    }
}

/// bold_of is the direct bold of word's runs in plain paragraph p: "on",
/// "off" or "absent"; None when the runs disagree or word is not there
/// once.
fn bold_of(p: &Plain, word: &str) -> Option<&'static str> {
    let mut found = p.text.match_indices(word);
    let (Some((at, _)), None) = (found.next(), found.next()) else {
        return None;
    };
    let start = p.text[..at].chars().count() as i64;
    let end = start + word.chars().count() as i64;
    let state = |run: Node| {
        let Some(b) = model::child_w(run, "rPr").and_then(|r| model::child_w(r, "b")) else {
            return Some("absent");
        };
        match model::attr(b, "val").as_deref() {
            None | Some("1" | "true" | "on") => Some("on"),
            Some("0" | "false" | "off") => Some("off"),
            _ => None,
        }
    };
    let segments = model::build_segments(p.node);
    let mut states = segments
        .iter()
        .filter(|g| g.start < end && g.end > start)
        .filter_map(|g| g.run)
        .map(state);
    let first = states.next()??;
    states.all(|s| s == Some(first)).then_some(first)
}

/// text_format_suite is text.format's value suite: the direct bold of the
/// first unique word of each plain paragraph, set with bold true, bold
/// false or clear. A target's address is the paragraph's and the word.
pub(crate) fn text_format_suite() -> Suite<'static, String, (String, String)> {
    Suite {
        name: "text.format bold".into(),
        read: Box::new(|path| {
            let bold = |p: Plain| {
                let word = fields_seq(&p.text).find(|w| {
                    w.len() >= 3
                        && p.text.matches(w).count() == 1
                        && !w.contains(['<', '"', '\\', '|'])
                })?;
                Some((
                    body_target(format!("{}|{word}", p.id)),
                    bold_of(&p, word)?.to_string(),
                ))
            };
            Ok(plain_paragraphs(path)?
                .into_iter()
                .filter_map(bold)
                .collect())
        }),
        show: Box::new(String::clone),
        set: Box::new(|t, v| (t.addr.clone(), v.clone())),
        vary: Box::new(|rng, _, cur| {
            let others: Vec<&str> = ["absent", "on", "off"]
                .into_iter()
                .filter(|s| s != cur)
                .collect();
            others[rng.int_n(others.len() as i64) as usize].into()
        }),
        apply: Box::new(|src, dst, ops| {
            let op = |(at, state): &(String, String)| {
                let (id, word) = at.split_once('|').expect("an address and a word");
                let (id, word, set) = match &**state {
                    "on" => (id, word, r#""bold":true"#),
                    "off" => (id, word, r#""bold":false"#),
                    "absent" => (id, word, r#""clear":["bold"]"#),
                    _ => ("0FFFFFF0", "x", r#""bold":true"#), // the failing operation
                };
                format!(
                    r#"{{"op":"text.format","at":"{id}","select":{},{set}}}"#,
                    quote(word)
                )
            };
            let plan: Vec<String> = ops.iter().map(op).collect();
            run_plan(src, dst, laws::DIRECT, &format!("[{}]", plan.join(",")))
        }),
        refused: Box::new(|e| refusal(e).is_some()),
        units: docx_edit::units(),
        owns: Box::new(|t, e| owns_paragraph(t.addr.split('|').next().unwrap_or_default(), e)),
        fail: Box::new(|| ("x|y".into(), "fail".into())),
        undo: None,
        sticky: None,
        budget: 6,
    }
}

/// The value laws, and the change-mode law of bold, colour and size on a
/// unique word, and of clearing them.
#[test]
fn text_format_laws() {
    let mut reports = Vec::new();
    for (seed, input) in (0..).zip(law_inputs()) {
        let doc = stored_ids(&input);
        let input = doc.path.clone();
        reports.push(text_format_suite().check(&input, seed));
        let Some((id, word)) = unique_word(&input) else {
            continue;
        };
        let op =
            |set: &str| format!(r#"{{"op":"text.format","at":"{id}","select":"{word}",{set}}}"#);
        let plans = [
            (
                "set",
                format!(
                    "[{}]",
                    op(r##""bold":true,"color":"#C00000","font_size":14.5,"highlight":"yellow""##)
                ),
            ),
            (
                "clear",
                format!(
                    "[{}]",
                    op(r#""clear":["bold","italic","color","font_size"],"underline":false"#)
                ),
            ),
            (
                "twice",
                format!(
                    "[{},{}]",
                    op(r#""italic":true"#),
                    op(r#""superscript":true"#)
                ),
            ),
        ];
        check_spans("text.format", &input, &plans);
    }
    exercised(&reports, 31);
}
