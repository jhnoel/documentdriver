//! The change-mode law of list.set.
use crate::laws_test::{body_paragraph_ids, joined_suite, law_inputs, project_no_source, refusal};

/// mask_list_ids replaces the number of every data-list attribute in the
/// projection s.
fn mask_list_ids(s: &str) -> String {
    let mut parts = s.split(r#"data-list=\""#);
    let first = parts.next().unwrap_or_default().to_string();
    parts.fold(first, |out, p| {
        out + r#"data-list=\"N"# + p.trim_start_matches(|c: char| c.is_ascii_digit())
    })
}

/// A new list over two paragraphs, a bullet list with a start, leaving
/// lists, and joining the document's first list instance.
#[test]
fn list_set_laws() {
    for input in law_inputs() {
        let ids = body_paragraph_ids(&input);
        let [a, b, ..] = &ids[..] else { continue };
        for (name, fields) in [
            ("new", r#""format":"decimal""#),
            ("bullet", r#""format":"bullet","level":1,"start":3"#),
            ("remove", r#""remove":true"#),
            ("join", r#""num_id":1"#),
        ] {
            let ops = format!(r#"[{{"op":"list.set","at":["{a}","{b}"],{fields}}}]"#);
            let mut s = joined_suite(format!("list.set {name}"), ops);
            s.guarded = Some(Box::new(|mode, e| {
                mode == laws::TRACK && refusal(e).is_some_and(|d| d.code == "refused_in_mode")
            }));
            if name == "join" {
                // Track mode joins an instance nothing refers to yet
                // through a clone of its own: direct equals accepted track
                // up to the relabelling of new list ids.
                s.project = Box::new(|path| Ok(mask_list_ids(&project_no_source(path)?)));
            }
            s.check(&input);
        }
    }
}
