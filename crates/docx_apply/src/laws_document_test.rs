//! The laws of document.set_even_odd_headers.
use crate::laws_section_test::{apply_ops, section_mode_suite, stored_section_ids};
use crate::laws_test::{law_inputs, read_file, refusal};
use docx_model as model;
use laws::{ModeClass, Suite, Target};

/// set_op is the operation that sets the document's setting to on.
fn set_op(on: bool) -> String {
    format!(r#"{{"op":"document.set_even_odd_headers","even_and_odd":{on}}}"#)
}

/// even_odd_suite is the five laws of document.set_even_odd_headers: one
/// target, the document's setting in its settings part (a document without
/// one has no target: adding the part is not an untargeted-law change).
fn even_odd_suite() -> Suite<'static, bool, String> {
    Suite {
        name: "document.set_even_odd_headers".into(),
        read: Box::new(|path| {
            let d = model::open_document(&read_file(path))?;
            let part = d.pkg.settings_part_name();
            let Some(root) = d
                .pkg
                .part(&part)
                .and_then(|x| x.root())
                .filter(|&r| model::is_w(r, "settings"))
            else {
                return Ok(Vec::new());
            };
            let on = model::child_w(root, "evenAndOddHeaders")
                .is_some_and(|n| !matches!(&*model::attr_or(n, "val"), "0" | "false" | "off"));
            Ok(vec![(
                Target {
                    part,
                    addr: "document".into(),
                },
                on,
            )])
        }),
        show: Box::new(bool::to_string),
        set: Box::new(|_, &on| set_op(on)),
        vary: Box::new(|_, _, on| !on),
        apply: Box::new(|src, dst, ops| apply_ops(src, dst, laws::DIRECT, ops)),
        refused: Box::new(|e| refusal(e).is_some()),
        units: docx_edit::units(),
        owns: Box::new(|_, _| true),
        fail: Box::new(|| r#"{"op":"section.set_margins","at":"section:999","top":1}"#.into()),
        undo: None,
        sticky: None,
        budget: 0,
    }
}

/// The five laws, and the change-mode law: track mode refuses it.
#[test]
fn even_odd_headers_laws() {
    let mut read_back = 0;
    for input in law_inputs() {
        let rep = even_odd_suite().check(&stored_section_ids(&input).path, 4);
        assert_eq!(
            (rep.unreadable, rep.inverse_ok),
            (0, rep.targets),
            "{input}: {rep:?}"
        );
        read_back += rep.inverse_ok;
        for on in [true, false] {
            let mut s = section_mode_suite(ModeClass::OnlyDirect, &format!("[{}]", set_op(on)));
            s.guarded = Some(Box::new(|mode, e| {
                mode == laws::TRACK && refusal(e).is_some_and(|d| d.code == "refused_in_mode")
            }));
            s.check(&input);
        }
    }
    assert_eq!(read_back, 2, "settings that read back");
}
