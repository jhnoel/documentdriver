use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// seedProps are the w:rPr properties the HTML carries, by local name, in
/// runPropertiesOf's terms, each with the part of a formatting that is
/// its value.
// PORT: the Go variable seedProps (seed.go:17); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn seed_props() -> Vec<(String, Rc<dyn Fn(&docx_html::Fmt) -> docx_html::Fmt>,)> {
    todo!()
}

/// keptForNewText are the w:rPr properties read does not show that new
/// text keeps from the run at its place: fonts (their other scripts'),
/// complex-script bold, italic and size, language and proofing. Nothing
/// that hides, moves or restyles text (w:vanish, w:caps, w:position, an
/// effect) is among them.
pub(crate) static KEPT_FOR_NEW_TEXT: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("bCs", true),
    ("iCs", true),
    ("lang", true),
    ("noProof", true),
    ("rFonts", true),
    ("szCs", true),
]));

/// seedShown reports whether property local is one the HTML carries.
pub(crate) fn seed_shown(local: &str) -> bool {
    todo!()
}

/// KeptForNewText returns the bytes of what a changed seed (RunSeed.Changed)
/// copies of run properties rpr (nil for none) besides the properties the
/// HTML carries: the keptForNewText children, in order. Two runs with the
/// same such bytes seed new text alike.
pub fn kept_for_new_text(rpr: impl Into<Option<Node>>) -> String {
    todo!()
}

/// SameAsShown reports whether formatting f is what the seed's run
/// already has: every property f carries equals the run's direct value
/// or the value it resolves to (an unset property counts as the direct
/// one when the run sets none).
pub fn same_as_shown(f: &docx_html::Fmt, seed: &docx_html::RunSeed) -> bool {
    todo!()
}

/// SameOnParagraph is SameAsShown for a run read shows only through its
/// paragraph (a paragraph of line breaks alone): of its formatting read
/// shows on the paragraph only the font, colour, size and bold or italic
/// switched off (view's inheritable formatting), so only those count.
pub fn same_on_paragraph(f: &docx_html::Fmt, seed: &docx_html::RunSeed) -> bool {
    todo!()
}

/// changedProp reports whether the property only selects differs in f
/// from both the seed's direct and its resolved formatting.
pub(crate) fn changed_prop(only: &mut dyn FnMut(&docx_html::Fmt) -> docx_html::Fmt, f: &docx_html::Fmt, seed: &docx_html::RunSeed) -> bool {
    todo!()
}

/// onResets returns f without the reset bits of the properties it
/// switches on: the HTML input marks a property it names (<b>) as reset
/// too, and a reset only means something for a property that is off.
pub(crate) fn on_resets(f: &mut docx_html::Fmt) -> docx_html::Fmt {
    todo!()
}

impl Builder {
    /// seededProperties gives run r (placed, held by the builder's handle)
    /// the properties of f starting from the seed's run: a copy of its w:rPr
    /// (recorded as a copy, so it may keep the source's faults), with each
    /// property f carries that differs from what the run shows set, reset or
    /// removed (rFonts keeps its other scripts' fonts; a theme font or colour
    /// that would override the new value goes). A copy left empty goes.
    pub(crate) fn seeded_properties(&self, r: impl Into<Option<Node>>, f: &docx_html::Fmt, seed: &docx_html::RunSeed) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// ChangedDiffers reports whether a changed seed of seed's run
/// (RunSeed.Changed) would give new text other properties than seed
/// itself: its w:rPr has a property dropForNewText removes, or a
/// character style read does not show.
pub fn changed_differs(seed: &docx_html::RunSeed) -> bool {
    todo!()
}

/// dropForNewText removes from rpr, a copy for new text, every property
/// that is neither one the HTML carries nor one new text keeps
/// (keptForNewText).
pub(crate) fn drop_for_new_text(h: &ooxml_edit::Handle, rpr: Node) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// removeProp removes property local from rpr (nil: there is none): the
/// element, or for rFonts its ascii and hAnsi fonts (and their themes),
/// the element only when no font is left.
pub(crate) fn remove_prop(b: &Builder, rpr: impl Into<Option<Node>>, local: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
