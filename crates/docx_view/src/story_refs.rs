use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;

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
    pub refs: BTreeMap<String, String>,
}

/// ReadStory renders story part, a header or footer part of d, as read
/// renders it (the markup view in agent form, renderChromeInner) and
/// returns what that render wrote, its images named as read names them
/// (AliasSources), so header.set and footer.set take back exactly what
/// read sends. A part that is absent or does not parse
/// is a blank story.
pub fn read_story(
    d: &Rc<docx_model::Document>,
    part: &str,
    opt: &Options,
) -> std::result::Result<Story, gostd::Error> {
    let r = new_renderer(d, &d.xml, View::Markup, opt, Overlay::default(), true);
    let story = r.story_para_ids(&d.para_ids().ids);
    r.story.replace(Some(Rc::new(story)));
    r.shown.replace(Some(BTreeMap::new()));
    let (mut html, _, blank, sink) = r.render_chrome_inner(part);
    if let Some(err) = r.err.take() {
        return Err(err);
    }
    if sink.is_some_and(|s| !s.sources.borrow().is_empty()) {
        html = alias_sources(&html, &docx_model::asset_aliases(&d.pkg));
    }
    Ok(Story {
        html,
        blank,
        refs: r.shown.take().unwrap_or_default(),
    })
}

impl PartCtx {
    /// shownRef records, when the render collects them (ReadStory), that
    /// the markup gives equation or placeholder key n the address ref.
    pub(crate) fn shown_ref(&self, n: Node, ref_: &str) {
        if self.r.shown.borrow().is_none() {
            return;
        }
        if let Some(wide) = self.story_ref(n)
            && let Some(shown) = self.r.shown.borrow_mut().as_mut()
        {
            shown.insert(wide.to_string(), ref_.to_string());
        }
    }
}
