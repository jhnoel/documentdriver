//! The change-mode law of paragraph.delete.
use crate::laws_test::{body_paragraph_ids, joined_suite, law_inputs};
use laws::{ModeClass, ModeSuite};

/// delete_op is the plan that deletes the paragraphs ids.
pub(crate) fn delete_op(ids: &[String]) -> String {
    format!(
        r#"[{{"op":"paragraph.delete","at":["{}"]}}]"#,
        ids.join(r#"",""#)
    )
}

/// The first, a middle, the last, two consecutive and all body paragraphs,
/// and on the write fixtures every body paragraph one at a time (each
/// paragraph kind: own pending insertions, foreign revisions, before a
/// table, ending a section, last of the body).
#[test]
fn delete_paragraphs_laws() {
    for input in law_inputs() {
        let ids = body_paragraph_ids(&input);
        let (n, mid) = (ids.len(), ids.len() / 2);
        assert!(n > 0, "{input}: no body paragraph");
        let mut plans = vec![("first", &ids[..1]), ("last", &ids[n - 1..])];
        if n > 2 {
            plans.extend([
                ("middle", &ids[mid..=mid]),
                ("two", &ids[mid - 1..=mid]),
                ("all", &ids[..]),
            ]);
        }
        if input.contains("docx/sources") {
            plans.extend(ids.chunks(1).map(|id| ("paragraph", id)));
        }
        for (name, at) in plans {
            ModeSuite {
                class: ModeClass::Whole,
                ..joined_suite(format!("paragraph.delete {name} {at:?}"), delete_op(at))
            }
            .check(&input);
        }
    }
}
