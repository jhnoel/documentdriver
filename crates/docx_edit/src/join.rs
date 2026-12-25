use crate::*;
use docx_model::{BODY_MILESTONES, is_element, is_rev_del, is_rev_ins, is_w};
use gostd::strings::to_upper;
use ooxml_tree::Node;

/// Join is one paragraph join a plan made: Absorbed's identity is gone and
/// Survivor's remains (addresses as read shows them at open, or ids bound
/// since).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Join {
    pub survivor: String,
    pub absorbed: String,
}

/// comment_mark reports whether n is a run that holds only a comment's
/// reference, which stands after the text it comments on and is no text.
pub fn comment_mark(n: Node) -> bool {
    is_w(n, "r")
        && n.elements_seq().any(|c| is_w(c, "commentReference"))
        && n.elements_seq()
            .all(|c| is_w(c, "rPr") || is_w(c, "commentReference"))
}

/// HasContent reports whether paragraph p has live content: an element
/// other than its properties, a pending deletion, a body-level range
/// marker, a comment's reference, or an insertion, hyperlink, simple field or other inline
/// wrapper that holds no live content itself. A simple field with nothing
/// in it counts: Word computes its result. A hyperlink left with only deleted content or range
/// markers goes when its deletion is accepted (revision.accept's
/// DropEmptiedLinks, and direct mode after it), so it is not the content
/// an identity follows: direct mode, which joins before it drops the
/// link, decides as track then accept does (ruling B37, R9).
pub fn has_content(p: Node) -> bool {
    p.children_seq().any(|c| {
        if !is_element(c)
            || is_w(c, "pPr")
            || is_rev_del(c)
            || comment_mark(c)
            || BODY_MILESTONES.iter().any(|l| is_w(c, l))
        {
            return false;
        }
        // The properties of the wrapper p is.
        if ["smartTagPr", "customXmlPr", "fldData"]
            .iter()
            .any(|l| is_w(c, l))
        {
            return false;
        }
        !is_wrapper(c) || has_content(c) || (is_w(c, "fldSimple") && !c.has_elements())
    })
}

/// inlineWrappers are the elements around paragraph content that show
/// nothing of their own, besides the insertion wrappers.
const INLINE_WRAPPERS: &[&str] = &[
    "hyperlink",
    "fldSimple",
    "smartTag",
    "customXml",
    "dir",
    "bdo",
];

/// isWrapper reports whether n is an insertion or one of the
/// inlineWrappers: it has live content when something in it has.
fn is_wrapper(n: Node) -> bool {
    is_rev_ins(n) || INLINE_WRAPPERS.iter().any(|l| is_w(n, l))
}

/// IdentityMoves reports whether joining paragraph absorbed into survivor
/// (absorbed's mark removed, its content moved to the front of survivor)
/// moves absorbed's identity onto survivor: when absorbed has live content
/// and survivor has none, the joined paragraph is absorbed's text and
/// keeps its id. restored says that the join rejects an inserted mark, which
/// puts back together what the mark divided: there the id is absorbed's when
/// absorbed holds original content, whatever survivor holds, and when both
/// are pending insertions, survivor's mark too, so that there is no original
/// id to give back. It is
/// evaluated before the content moves. This is the one rule: the settled
/// final and original views and every operation that joins paragraphs decide
/// by it.
pub fn identity_moves(absorbed: Node, survivor: Node, restored: bool) -> bool {
    if restored {
        let pending = docx_model::paragraph_mark_ins(survivor).is_some();
        return holds_original(absorbed)
            || pending && has_content(absorbed) && !holds_original(survivor);
    }
    has_content(absorbed) && !has_content(survivor)
}

/// holds_original reports whether n, a paragraph or content of one, holds
/// something that is there when every pending insertion is rejected: content,
/// deleted content included, that is in no insertion. Properties, range
/// markers and comment references are not content.
pub fn holds_original(n: Node) -> bool {
    if is_rev_ins(n)
        || comment_mark(n)
        || BODY_MILESTONES.iter().any(|l| is_w(n, l))
        || ["pPr", "smartTagPr", "customXmlPr", "fldData"]
            .iter()
            .any(|l| is_w(n, l))
    {
        return false;
    }
    if is_w(n, "p") || is_wrapper(n) && n.has_elements() {
        return n.elements_seq().any(holds_original);
    }
    true
}

impl Workspace {
    /// JoinParagraphs records that paragraph absorbed is being joined into
    /// survivor through region h, in any story part (the body, a header, a
    /// footer, a note or a text box in one): call it before moving the
    /// content. When the identity moves (IdentityMoves), survivor takes
    /// absorbed's w14:paraId and w14:textId, both its stored attributes and
    /// its binding (an unstored id is written at Finish); otherwise survivor
    /// keeps its own. Either way the address that is gone stays
    /// recorded: the registry refuses it from then on, naming the survivor
    /// (Registry.Joined), and Joins lists the join for the plan's result. A
    /// paragraph that has no address is not recorded, so the address another
    /// part's paragraph holds keeps resolving to it (ruling B45). It returns
    /// the surviving id (ruling B37: the rule is the same in every story).
    pub fn join_paragraphs(
        &self,
        h: &ooxml_edit::Handle,
        survivor: Node,
        absorbed: Node,
        restored: bool,
    ) -> gostd::Result<String> {
        let part = h.part();
        let main = part == self.doc;
        // A paragraph made in this plan has its stored id alone.
        let id = |p| self.story_address(p);
        let (mut keep, mut gone) = (id(survivor), id(absorbed));
        let reg = self.registry();
        if identity_moves(absorbed, survivor, restored) {
            std::mem::swap(&mut keep, &mut gone);
            for local in ["paraId", "textId"] {
                let (from, to) = (stored_attr(absorbed, local), stored_attr(survivor, local));
                if !from.is_empty() {
                    let v = absorbed.attr(from).unwrap_or_default();
                    let mut to = to.to_string();
                    if to.is_empty() {
                        let w14 = w14();
                        to = format!("{}:{local}", w14.prefix);
                        self.core
                            .ensure_root_namespace(part, w14.prefix, w14.uris[0], true)?;
                    }
                    h.set_node_attr(survivor, &to, &v)?;
                } else if !to.is_empty() {
                    h.remove_node_attr(survivor, to)?;
                }
            }
            if !main {
                let mut stories = self.stories.borrow_mut();
                stories.remove(&gone);
                stories.insert(keep.clone(), (part.to_string(), survivor));
            }
            let known = self.para_id(absorbed);
            let made = (!main && known.is_none()).then(|| docx_model::ParaID {
                id: keep.clone(),
                ord: -1,
            });
            if let Some(aid) = known.or(made) {
                self.ids.borrow_mut().insert(survivor, aid);
                let mut repaired = self.repaired.borrow_mut();
                let r = repaired.get(&absorbed).copied().unwrap_or(false);
                repaired.insert(survivor, r);
            }
        }
        if !gone.is_empty() && !keep.is_empty() {
            self.joins.borrow_mut().push(Join {
                survivor: keep.clone(),
                absorbed: gone.clone(),
            });
            if main {
                reg.join(&gone, &keep, survivor);
            } else if gone != keep {
                // Outside the main document the registry binds no
                // paragraph: the survivor is found by its stored id. The
                // gone address is read's, so it never names a paragraph of
                // another part that stays.
                reg.joined.borrow_mut().insert(gone, keep.clone());
            }
        }
        Ok(keep)
    }
}

/// storedParaID returns paragraph p's stored w14:paraId in upper case, or
/// "".
pub(crate) fn stored_para_id(p: Node) -> String {
    match stored_attr(p, "paraId") {
        "" => String::new(),
        name => to_upper(&p.attr(name).unwrap_or_default()),
    }
}

/// storedAttr returns the qualified name of p's attribute with local name
/// local (any prefix), or "".
pub(crate) fn stored_attr(p: Node, local: &str) -> &'static str {
    p.attr_names_seq()
        .find(|name| {
            !name.starts_with("xmlns:")
                && (*name == local || name.strip_suffix(local).is_some_and(|q| q.ends_with(':')))
        })
        .unwrap_or("")
}

impl Workspace {
    /// Joins returns the paragraph joins made so far, in order.
    pub fn joins(&self) -> Vec<Join> {
        self.joins.borrow().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// para parses one paragraph with content.
    fn para(content: &str) -> Node {
        let xml = format!(
            r#"<w:p xmlns:w="{}" xmlns:w14="{}" w14:paraId="0000000a">{content}</w:p>"#,
            wml().uris[0],
            w14().uris[0]
        );
        ooxml_tree::parse(xml.as_bytes()).unwrap().root().unwrap()
    }

    #[test]
    fn content_an_identity_follows() {
        for (content, want) in [
            ("", false),
            ("<w:pPr/>", false),
            ("<w:pPr/><w:r/>", true),
            (r#"<w:del w:id="1"><w:r/></w:del>"#, false),
            (r#"<w:ins w:id="1"/>"#, false),
            (r#"<w:ins w:id="1"><w:r/></w:ins>"#, true),
            (
                r#"<w:bookmarkStart w:id="1"/><w:bookmarkEnd w:id="1"/>"#,
                false,
            ),
            (
                r#"<w:hyperlink><w:del w:id="1"><w:r/></w:del></w:hyperlink>"#,
                false,
            ),
            ("<w:hyperlink><w:r/></w:hyperlink>", true),
            (
                r#"<w:ins w:id="2"><w:del w:id="1"><w:r/></w:del></w:ins>"#,
                false,
            ),
            (
                r#"<w:fldSimple w:instr="PAGE"><w:del w:id="1"><w:r/></w:del></w:fldSimple>"#,
                false,
            ),
            (r#"<w:fldSimple w:instr="PAGE"/>"#, true),
            (r#"<w:fldSimple w:instr="PAGE"><w:r/></w:fldSimple>"#, true),
            (
                r#"<w:smartTag><w:smartTagPr/><w:del w:id="1"><w:r/></w:del></w:smartTag>"#,
                false,
            ),
            ("<w:smartTag><w:smartTagPr/><w:r/></w:smartTag>", true),
            (
                r#"<w:dir w:val="rtl"><w:hyperlink><w:del w:id="1"><w:r/></w:del></w:hyperlink></w:dir>"#,
                false,
            ),
            ("<w:sdt/>", true),
        ] {
            assert_eq!(has_content(para(content)), want, "{content}");
        }
        assert!(identity_moves(para("<w:r/>"), para(""), false));
        assert!(!identity_moves(para("<w:r/>"), para("<w:r/>"), false));
        assert!(identity_moves(para("<w:r/>"), para("<w:r/>"), true));
        let inserted = r#"<w:ins w:id="1"><w:r/></w:ins>"#;
        assert!(!identity_moves(para(inserted), para("<w:r/>"), true));
        assert!(!identity_moves(para(""), para(""), true));
    }

    #[test]
    fn stored_ids_whatever_the_prefix() {
        let p = para("");
        assert_eq!(stored_attr(p, "paraId"), "w14:paraId");
        assert_eq!(para_id_attr(p), "w14:paraId");
        assert_eq!(stored_attr(p, "textId"), "");
        assert_eq!(stored_para_id(p), "0000000A");
    }
}
