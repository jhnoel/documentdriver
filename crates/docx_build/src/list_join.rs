use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Lists {
    /// Join takes paras, the list paragraphs of one story's html in document
    /// order, against numbering, the document's numbering. Every list whose
    /// data-list names a defined list joins it (Apply then gives its
    /// paragraphs that w:numId, or nothing when the paragraph's style gives
    /// it that membership already, as a style read shows on a list item
    /// can); the others are returned, in order, for Plan. A joining list
    /// that differs from what read shows is an AttributeError.
    pub fn join(&mut self, paras: &[docx_html::ParaAttrs], numbering: &docx_model::Numbering) -> std::result::Result<Vec<docx_html::ListAttrs>, gostd::Error> {
        todo!()
    }
}

/// checkJoin checks list a, which joins the defined list its data-list
/// names, against info, what read shows for its first paragraph (ok
/// false: the definition has no level a.Level).
pub(crate) fn check_join(a: &docx_html::ListAttrs, info: &JoinInfo) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// formatAttr names the attribute a list's format came from as read
/// writes it: type for the formats type spells (decimal, letters,
/// Roman numerals), data-format for the others (a <ul> is bullet).
pub(crate) fn format_attr(format: &str) -> String {
    todo!()
}

/// joinInfo is what read shows for a joining list's paragraph: ok false
/// when its level is not defined.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct JoinInfo {
    pub list_info: docx_model::ListInfo,
    pub(crate) ok: bool,
}

/// definedLists returns the data-list values of story that name a list
/// the numbering defines: a w:num with at least one level read can show.
pub(crate) fn defined_lists(story: &[docx_html::ListAttrs], numbering: &docx_model::Numbering) -> std::result::Result<std::collections::BTreeMap<String, bool>, gostd::Error> {
    todo!()
}

/// styleLists returns, for each paragraph style of the joining paragraphs
/// of paras (their data-list in join), the list membership read shows for
/// a paragraph of that style alone, as membershipKey spells it; a style
/// that gives none is left out.
pub(crate) fn style_lists(paras: &[docx_html::ParaAttrs], join: &std::collections::BTreeMap<String, bool>, numbering: &docx_model::Numbering) -> std::result::Result<std::collections::BTreeMap<String, String>, gostd::Error> {
    todo!()
}

/// membershipKey is a list membership, w:numId and level, as styleLists
/// keys it.
pub(crate) fn membership_key(num_id: &str, level: u32) -> String {
    todo!()
}

/// listInfos returns what read shows for each of paras, list paragraphs
/// with a data-list, written in order as one story whose paragraphs carry
/// only their w:numPr.
pub(crate) fn list_infos(paras: &[docx_html::ListAttrs], numbering: &docx_model::Numbering) -> std::result::Result<Vec<JoinInfo>, gostd::Error> {
    todo!()
}

/// shownLists returns what read shows for a story of one paragraph per
/// pPrs entry, in order, each holding only that w:pPr content: read's
/// own count, model.Numbering.ListInfo.
pub(crate) fn shown_lists(p_prs: &[String], numbering: &docx_model::Numbering) -> std::result::Result<Vec<JoinInfo>, gostd::Error> {
    todo!()
}
