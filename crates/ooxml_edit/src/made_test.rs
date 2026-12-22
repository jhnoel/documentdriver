use crate::edit_test::*;
use crate::*;

/// Made tells what the plan made from what the input held, across the
/// verbs that move an element to a new parent. Created stays true for an
/// input element under a new one (its contract); Made does not.
#[test]
fn made() {
    let (ws, body) = open();
    let ps = paras(body);
    let (in_run1, in_run2) = (ps[0].elements()[0], ps[1].elements()[1]);
    let fresh = parse_at(&ws, body, "<w:p><w:r><w:t>new</w:t></w:r></w:p>");
    let pos = ws
        .slot_end(body, "w:CT_Body", &w("p"), true, None, None)
        .unwrap();
    ws.insert(DOC_PART, pos, fresh, &[]).unwrap();
    let fresh_run = fresh.elements()[0];
    // An input run moved into the new paragraph, and the new paragraph's
    // run moved into an input paragraph.
    ws.move_(DOC_PART, in_run1, into(fresh)).unwrap();
    ws.move_(DOC_PART, fresh_run, into(ps[0])).unwrap();
    // An input run wrapped in a new element.
    let h = ws.target(DOC_PART, "p", &[ps[1]]);
    let wrap = h.wrap(in_run2, in_run2, &w("ins"), &[]).unwrap();
    for (name, n, made, created) in [
        ("input paragraph", ps[0], false, false),
        ("new paragraph", fresh, true, true),
        (
            "input run moved into the new paragraph",
            in_run1,
            false,
            true,
        ),
        ("its text", in_run1.elements()[0], false, true),
        (
            "new run moved into an input paragraph",
            fresh_run,
            true,
            false,
        ),
        ("its text", fresh_run.elements()[0], true, false),
        ("new wrapper", wrap, true, true),
        ("input run wrapped", in_run2, false, true),
    ] {
        assert_eq!(ws.made(n), made, "{name}: made");
        assert_eq!(ws.created(n), created, "{name}: created");
    }
    // Unwrapping keeps each child's answer.
    h.unwrap(wrap).unwrap();
    assert!(!ws.made(in_run2), "input run unwrapped");
}
