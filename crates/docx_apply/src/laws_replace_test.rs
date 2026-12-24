//! The laws of paragraph.replace: its change modes, and what read writes,
//! apply accepts.
use crate::laws_test::{
    body_paragraph_ids, joined_suite, law_inputs, read_file, refusal, run_plan,
};
use docx_read::Options;
use ooxml_tree::Node;
use std::rc::Rc;

/// replace_op is the plan that replaces paragraph at by html, deleting the
/// content del.
pub(crate) fn replace_op(at: &str, html: &str, del: &[String]) -> String {
    let html = gostd::json::to_string(html).unwrap();
    let del = if del.is_empty() {
        String::new()
    } else {
        format!(r#","delete":["{}"]"#, del.join(r#"",""#))
    };
    format!(r#"[{{"op":"paragraph.replace","at":"{at}","html":{html}{del}}}]"#)
}

/// check_replace checks paragraph.replace's change-mode law for one plan.
fn check_replace(name: String, ops: &str, input: &str) {
    let mut s = joined_suite(format!("paragraph.replace {name}"), ops);
    s.guarded = Some(Box::new(|mode, e| {
        let only = ["direct only", "contains a tracked change"];
        mode == laws::TRACK
            && refusal(e).is_some_and(|d| only.iter().any(|only| d.message.contains(only)))
    }));
    s.check(input);
}

/// document_markup is the markup of the document at path.
pub(crate) fn document_markup(path: &str) -> String {
    let opt = Options {
        equation: Some(Rc::new(|n: Node| docx_math::omml_to_la_te_x(n))),
        ..Default::default()
    };
    let object = docx_read::read(&read_file(path), "document", "", &opt)
        .unwrap()
        .object();
    object
        .get("markup")
        .and_then(|m| m.as_str())
        .expect("a document read has markup")
        .to_string()
}

/// element is the markup's <p> or heading element of paragraph id, when it
/// is on one line.
pub(crate) fn element(markup: &str, id: &str) -> Option<String> {
    let is_block = |tag: &str| {
        tag == "p"
            || tag
                .strip_prefix('h')
                .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'6']))
    };
    markup
        .match_indices(&format!(r#" id="{id}""#))
        .find_map(|(i, _)| {
            let start = markup[..i].rfind('<')?;
            if !is_block(&markup[start + 1..i]) {
                return None;
            }
            let open = i + markup[i..].find('>')? + 1;
            let (close, _) = markup[open..].match_indices("</").find(|&(k, _)| {
                markup[open + k + 2..]
                    .split_once('>')
                    .is_some_and(|(tag, _)| is_block(tag))
            })?;
            let end = open + close;
            let end = end + markup[end..].find('>')? + 1;
            (!markup[open..end].contains('\n')).then(|| markup[start..end].to_string())
        })
}

/// content_refs are the addresses of the equations and placeholders in the
/// markup m.
fn content_refs(m: &str) -> Vec<String> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let is_ref = |r: &str| {
        let Some((para, content)) = r.split_once('/') else {
            return false;
        };
        let (id, copy) = para.split_once('~').unwrap_or((para, "2"));
        let hex = id.len() == 8 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F'));
        hex && digits(copy)
            && content
                .split_once(':')
                .is_some_and(|(kind, n)| matches!(kind, "opaque" | "equation") && digits(n))
    };
    m.split(r#"data-ref=""#)
        .skip(1)
        .filter_map(|s| s.split('"').next())
        .filter(|r| is_ref(r))
        .map(String::from)
        .collect()
}

/// strip_style drops the paragraph CSS a round trip may write directly
/// that came from the style.
fn strip_style(s: &str) -> String {
    let mut parts = s.trim().split(r#" style=""#);
    let first = parts.next().unwrap_or_default().to_string();
    parts.fold(first, |out, p| {
        out + p.split_once('"').expect("a closed attribute").1
    })
}

/// Every body paragraph sent back as read shows it (refused only for its
/// target: a comment, a tracked change or a field that is no one
/// placeholder), and replaced by new text with all its equations and
/// placeholders deleted.
#[test]
fn replace_paragraph_laws() {
    let (mut applied, mut with_refs) = (0, 0);
    for input in law_inputs() {
        let mut ids = body_paragraph_ids(&input);
        if ids.len() > 12 {
            ids.drain(6..ids.len() - 6);
        }
        let markup = document_markup(&input);
        for id in ids {
            let Some(m) = element(&markup, &id) else {
                continue;
            };
            let refs = content_refs(&m);
            with_refs += usize::from(!refs.is_empty());
            let same = replace_op(&id, &m, &[]);
            check_replace(format!("{id} as read"), &same, &input);
            check_replace(
                format!("{id} new"),
                &replace_op(&id, "New <b>text</b>", &refs),
                &input,
            );
            let (doc, dir) = (laws::private(&input), laws::TempDir::new());
            let out = dir.file("out.docx");
            if let Err(e) = run_plan(&doc.path, &out, laws::DIRECT, &same) {
                let d = refusal(&e).unwrap_or_else(|| panic!("{input} {id}: {e}"));
                // A tracked change is no target's fault, but its tags are
                // not content.
                let tags = d.message.contains("tag is not content")
                    || d.message.starts_with("revision tags");
                let want = match tags {
                    true => ("invalid_operation", "ops[0].html"),
                    false => ("operation_failed", "ops[0].at"),
                };
                assert_eq!(
                    (&*d.code, &*d.path),
                    want,
                    "{input} {id}: read's markup refused: {}\n{m}",
                    d.message
                );
                continue;
            }
            applied += 1;
            let got = element(&document_markup(&out), &id).unwrap_or_default();
            assert_eq!(
                strip_style(&got),
                strip_style(&m),
                "{input} {id}: read's markup sent back reads differently"
            );
        }
    }
    assert!(
        applied > 0 && with_refs > 0,
        "{applied} paragraphs sent back as read, {with_refs} with equations or placeholders"
    );
}
