use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Reader {
    /// text projects the object's text body and defaults.
    pub(crate) fn text(self: &Rc<Self>, o: &Rc<Object>, e: impl Into<Option<Node>>, chain: &[Link], style: impl Into<Option<Node>>, ph_type: &str) {
        todo!()
    }
}

/// textSrc is one source of level defaults: a list style (a:lstStyle,
/// p:titleStyle, p:defaultTextStyle...) or a style fontRef.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TextSrc {
    pub(crate) list: Option<Node>,
    pub(crate) font_ref: Option<Node>,
    pub(crate) origin: pptx_derive::Origin,
}

impl Reader {
    /// textSources collects level-default sources for the object.
    pub(crate) fn text_sources(&self, o: &Object, chain: &[Link], style: impl Into<Option<Node>>, ph_type: &str) -> Vec<TextSrc> {
        todo!()
    }

    /// levelProps resolves the default paragraph and run properties of level
    /// lvl (1-based) through srcs, recording them as Props.
    pub(crate) fn level_props(&self, o: &Object, lvl: i64, srcs: &[TextSrc]) {
        todo!()
    }
}

/// bulletOf reads a paragraph's bullet choice: "none", "char:•" or
/// "autonum:arabicPeriod".
pub(crate) fn bullet_of(ppr: Node) -> Option<String> {
    todo!()
}

impl Reader {
    /// html projects a text body as an XHTML fragment of local formatting, in
    /// the text grammar (internal/pptx/ops/text): text.ReadBodyWith reads it, with
    /// the slide's theme for displayed colours and its relationships for
    /// hyperlink targets, and text.RenderAt writes it, so that the views
    /// show exactly what text.set reads back. Inherited formatting is not
    /// repeated in the HTML; it appears in the resolved level defaults.
    /// Equations show as placeholders under the address at of the text (the
    /// object, or a table cell).
    pub(crate) fn html(self: &Rc<Self>, o: &Rc<Object>, body: Node, at: &str) -> (String, std::collections::BTreeMap<i64, bool>) {
        todo!()
    }

    /// mathOmissions records what the HTML does not show of equations
    /// (a14:m): the content of one in the paragraph, which shows as a
    /// placeholder, and the whole of one in a paragraph's
    /// mc:AlternateContent, which does not show at all.
    pub(crate) fn math_omissions(&self, o: &Object, n: Node) {
        todo!()
    }

    /// mathIn is mathOmissions over the children of n, inMC when n is inside
    /// a paragraph's mc:AlternateContent.
    pub(crate) fn math_in(&self, o: &Object, n: Node, in_mc: bool) {
        todo!()
    }
}

/// textCtx resolves a text body's colours through the slide's theme (the
/// read half the colour codecs share, recording failures on the object)
/// and its hyperlinks through the slide's relationships.
#[derive(Clone)]
pub(crate) struct TextCtx {
    pub(crate) r: Rc<Reader>,
    pub(crate) o: Rc<Object>,
}

impl pptx_ops_text::Ctx for TextCtx {
    fn color(&self, prop: &str, el: Option<Node>) -> Option<String> {
        todo!() // PORT: call the method of the same name
    }
    fn link(&self, rid: &str) -> Option<(String, bool)> {
        todo!() // PORT: call the method of the same name
    }
}

impl TextCtx {
    /// Color returns the hex of a colour element, or false.
    pub fn color(&self, prop: &str, el: impl Into<Option<Node>>) -> Option<String> {
        todo!()
    }

    /// Link returns the target and external flag of a relationship.
    pub fn link(&self, rid: &str) -> Option<(String, bool)> {
        todo!()
    }
}
