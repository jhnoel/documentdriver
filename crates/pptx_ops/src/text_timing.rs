use gostd::Result;
use pptx_ops_edit::Handle;

/// followAnimations runs write, which replaces the paragraphs of h's text,
/// and makes the slide's animations that name paragraphs of it by index
/// follow the ones write kept. Where they went is certain or nothing
/// changes (text.Moves, edit.Handle.MoveParagraphTargets): the versions of
/// an object in mc:AlternateContent must agree on it too.
pub(crate) fn follow_animations(h: &Handle, write: impl FnOnce() -> Result<()>) -> Result<()> {
    let targets = h.paragraph_targets();
    if targets.is_empty() {
        return write();
    }
    let before = para_keys(h);
    write()?;
    let after = para_keys(h);
    let moves = pptx_ops_text::moves(&before[0], &after[0]);
    let agree = |(b, a): (&Vec<String>, &Vec<String>)| pptx_ops_text::moves(b, a) == moves;
    if !before.iter().zip(&after).skip(1).all(agree) {
        return Ok(());
    }
    h.move_paragraph_targets(&targets, &moves)
}

/// paraKeys returns the paragraph keys (text.ParaKeys) of each branch.
fn para_keys(h: &Handle) -> Vec<Vec<String>> {
    let rels = h.rels();
    (0..h.branches())
        .map(|i| pptx_ops_text::para_keys(h.text_body(i), Some(&rels)))
        .collect()
}
