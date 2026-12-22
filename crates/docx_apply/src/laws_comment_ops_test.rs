//! The change-mode laws of comment.reply, comment.set_status and
//! comment.delete: comments are not tracked, so both modes write the same.
use crate::laws_test::*;
use laws::private;

/// comment_ids are the ids of the w:comment records of the document at
/// path, roots and replies.
fn comment_ids(path: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for (name, part) in laws::parts(path).unwrap() {
        if !name.to_lowercase().ends_with("comments.xml") {
            continue;
        }
        for record in String::from_utf8(part)
            .unwrap()
            .split(r#"<w:comment w:id=""#)
            .skip(1)
        {
            let id = record.split('"').next().unwrap_or_default();
            if !id.is_empty()
                && id.bytes().all(|b| b.is_ascii_digit())
                && !ids.iter().any(|x| x == id)
            {
                ids.push(id.into());
            }
        }
    }
    ids
}

/// The change-mode law of comment.reply, comment.set_status (both
/// statuses) and comment.delete on the first and last comment of every law
/// input with comments; resolving twice writes nothing the second time, and
/// a reply goes with its thread.
#[test]
fn comment_op_laws() {
    let (mut resolved, mut threads) = (0, 0);
    for input in law_inputs() {
        let ids = comment_ids(&input);
        let (Some(first), Some(last)) = (ids.first(), ids.last()) else {
            continue;
        };
        for id in [first, last] {
            let at = format!(r#""at":"comment:{id}""#);
            let resolve = format!(r#"[{{"op":"comment.set_status",{at},"status":"resolved"}}]"#);
            let thread = format!(
                r#"[{{"op":"comment.reply",{at},"text":"r"}},{{"op":"comment.delete",{at}}}]"#
            );
            for (name, ops) in [
                (
                    "reply",
                    &format!(r#"[{{"op":"comment.reply",{at},"text":"A reply & more."}}]"#),
                ),
                ("resolve", &resolve),
                (
                    "reopen",
                    &format!(r#"[{{"op":"comment.set_status",{at},"status":"open"}}]"#),
                ),
                ("delete", &format!(r#"[{{"op":"comment.delete",{at}}}]"#)),
                ("thread", &thread),
            ] {
                same_modes(format!("comment {name} {id}"), ops).check(&input);
            }
            let doc = private(&input);
            let run = |ops: &str| run_plan(&doc.path, &doc.path, laws::DIRECT, ops);
            match run(&resolve) {
                Err(e) if refusal(&e).is_some() => continue,
                r => r.unwrap_or_else(|e| panic!("{input}: {e}")),
            }
            let once = read_file(&doc.path);
            run(&resolve).unwrap_or_else(|e| panic!("{input}: resolve again: {e}"));
            assert!(
                once == read_file(&doc.path),
                "{input}: resolving a resolved comment wrote changes"
            );
            resolved += 1;
            let doc = private(&input);
            if run_plan(&doc.path, &doc.path, laws::DIRECT, &thread).is_ok() {
                let left = comment_ids(&doc.path).len();
                assert!(
                    left < ids.len(),
                    "{input}: deleting comment {id} with its reply left {left} comments of {}",
                    ids.len()
                );
                threads += 1;
            }
        }
    }
    assert!(
        resolved > 0 && threads > 0,
        "{resolved} comments resolved, {threads} threads deleted"
    );
}
