use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Story is what read shows of a header or footer part (ReadStory).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Story {
    /// HTML is the markup read shows inside the part's <header> or
    /// <footer> element, its images' src the aliases read gives them
    /// (model.Assets), "" when Blank.
    pub html: String,
    /// Blank: read shows the story as an empty element.
    pub blank: bool,
    /// Refs are the addresses the markup gives the part's equations and
    /// placeholders, keyed by their story-wide addresses: "equation:N" or
    /// "opaque:N", N counted across every paragraph of the part in
    /// document order (storyRef, the paragraphs of text boxes included).
    /// A paragraph read addresses (a stored w14:paraId, storyParaIDs)
    /// gives "<id>/equation:N" or "<id>/opaque:N"; the others keep the
    /// story-wide address. One read does not show (in a text box's
    /// paragraph, inside a drawing read shows as one placeholder) has no
    /// entry.
    pub refs: std::collections::BTreeMap<String, String>,
}

/// ReadStory renders story part, a header or footer part of d, as read
/// renders it (the markup view in agent form, renderChromeInner) and
/// returns what that render wrote, its images named as read names them
/// (AliasSources), so header.set and footer.set take back exactly what
/// read sends. A part that is absent or does not parse
/// is a blank story.
pub fn read_story(d: &Rc<docx_model::Document>, part: &str, opt: &Options) -> std::result::Result<Story, gostd::Error> {
    todo!()
}

impl PartCtx {
    /// shownRef records, when the render collects them (ReadStory), that
    /// the markup gives equation or placeholder key n the address ref.
    pub(crate) fn shown_ref(&self, n: Node, ref_: &str) {
        todo!()
    }
}
