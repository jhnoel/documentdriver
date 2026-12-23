use crate::*;
use ooxml_tree::Node;
use std::collections::HashSet;
use std::rc::Rc;

impl Settler {
    /// emptiedLinks removes the hyperlinks that held a settled content wrapper
    /// and now hold nothing but range markers (Options.DropEmptiedLinks), and
    /// the simple fields an accepted deletion left the same way, which would
    /// compute their result again: the markers move just before the element,
    /// which goes. One that was empty before settling, or that holds anything
    /// else, stays.
    pub(crate) fn emptied_links(&self) -> std::result::Result<(), gostd::Error> {
        drop_emptied_links(&self.h, &self.links)
    }

    /// noteEmptied records the hyperlinks and simple fields that settled
    /// content wrapper w lies directly in, innermost first, for emptiedLinks:
    /// hyperlinks when Options.DropEmptiedLinks asks for it, simple fields when
    /// an accepted deletion takes their content.
    pub(crate) fn note_emptied(&mut self, w: Node) {
        let field = self.accept && docx_model::is_rev_del(w);
        let mut at = w.parent();
        while let Some(a) = at.filter(|&a| {
            (self.drop_links && docx_model::is_w(a, "hyperlink"))
                || (field && docx_model::is_w(a, "fldSimple"))
        }) {
            self.links.push(a);
            at = a.parent();
        }
    }
}

/// dropEmptiedLinks removes each hyperlink or simple field of links (which
/// held content that was deleted, settled or removed) that is still in its
/// document and holds nothing but range markers (and a field's own data):
/// the markers move just before it, in order, and it goes, through h. A
/// link listed twice is handled once, and one inside another before it,
/// which may hold nothing else.
pub(crate) fn drop_emptied_links(
    h: &ooxml_edit::Handle,
    links: &[Node],
) -> std::result::Result<(), gostd::Error> {
    let mut seen = HashSet::new();
    let mut inner: Vec<(usize, Node)> = Vec::new();
    for &hl in links {
        if seen.insert(hl) {
            let depth = std::iter::successors(hl.parent(), |a| a.parent()).count();
            inner.push((depth, hl));
        }
    }
    inner.sort_by_key(|&(depth, _)| std::cmp::Reverse(depth));
    for (_, hl) in inner {
        if !attached(hl) {
            continue;
        }
        let mut markers = hl.elements();
        if docx_model::is_w(hl, "fldSimple") {
            markers.retain(|&c| !docx_model::is_w(c, "fldData"));
        }
        if !markers.iter().all(|&c| is_range_marker(c)) {
            continue;
        }
        for m in markers {
            wrap(h.put_before(m, hl))?;
        }
        wrap(h.remove_node(hl))?;
    }
    Ok(())
}

impl Reviser {
    /// noteLinks records the hyperlinks and simple fields n lies in, inside
    /// its paragraph, as links whose content the reviser deleted or removed (Finish drops those
    /// it leaves empty: rulings B8).
    pub(crate) fn note_links(&self, h: &Rc<ooxml_edit::Handle>, n: Node) {
        let mut at = n.parent();
        while let Some(a) = at.filter(|&a| !docx_model::is_w(a, "p")) {
            if docx_model::is_w(a, "hyperlink") || docx_model::is_w(a, "fldSimple") {
                self.note_link(h, a);
            }
            at = a.parent();
        }
    }

    /// dropLinks removes the hyperlinks and simple fields noteLinks recorded that the operation
    /// left without content (only range markers, which stay in their place):
    /// in track mode those whose content was the author's own pending
    /// insertion, removed outright; in direct mode also those whose content
    /// Finish's acceptance removed. A link that still holds a tracked
    /// deletion is not empty, and one that was empty before was never
    /// recorded.
    pub(crate) fn drop_links(&self) -> std::result::Result<(), gostd::Error> {
        let links = self.links.borrow().clone();
        for (h, links) in by_handle(links.into_iter().map(|l| (l.h, l.n))) {
            drop_emptied_links(&h, &links)?;
        }
        Ok(())
    }

    /// NoteLink records hyperlink hl, made by the operation through h (one
    /// half of a split hyperlink) beside content the reviser deleted, as a
    /// link noteLinks would record: Finish drops it if it leaves it empty.
    pub fn note_link(&self, h: &Rc<ooxml_edit::Handle>, hl: Node) {
        self.links.borrow_mut().push(Shell {
            h: h.clone(),
            n: hl,
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::Mode;
    use crate::reviser::tests::{ann, body_of, parse, private};

    // The link's range markers are kept in its place; a tracked deletion
    // keeps the link (it holds the deleted text), and so does content left
    // beside it.
    #[test]
    fn delete_drops_emptied_links() {
        for (name, content, mode, want) in [
            (
                "direct",
                "<w:r><w:t>h</w:t></w:r>",
                Mode::Direct,
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:bookmarkStart w:id="0" w:name="b"/><w:bookmarkEnd w:id="0"/></w:p>"#,
            ),
            (
                "track keeps the deletion's link",
                "<w:r><w:t>h</w:t></w:r>",
                Mode::Track,
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:hyperlink w:anchor="x"><w:bookmarkStart w:id="0" w:name="b"/><w:del w:id="1" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>h</w:delText></w:r></w:del><w:bookmarkEnd w:id="0"/></w:hyperlink></w:p>"#,
            ),
            (
                "track, the author's own insertion",
                r#"<w:ins w:id="4" w:author="Ann"><w:r><w:t>h</w:t></w:r></w:ins>"#,
                Mode::Track,
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:bookmarkStart w:id="0" w:name="b"/><w:bookmarkEnd w:id="0"/></w:p>"#,
            ),
            (
                "direct, content beside it stays",
                "<w:r><w:t>h</w:t></w:r><w:r><w:t>i</w:t></w:r>",
                Mode::Direct,
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:hyperlink w:anchor="x"><w:bookmarkStart w:id="0" w:name="b"/><w:r><w:t>i</w:t></w:r><w:bookmarkEnd w:id="0"/></w:hyperlink></w:p>"#,
            ),
        ] {
            let x = parse(&format!(
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:hyperlink w:anchor="x"><w:bookmarkStart w:id="0" w:name="b"/>{content}<w:bookmarkEnd w:id="0"/></w:hyperlink></w:p>"#
            ));
            let r = ann(mode);
            let link = docx_model::descendants(x.body().unwrap(), &mut |n| {
                docx_model::is_w(n, "hyperlink")
            })[0];
            let target = docx_model::descendants(link, &mut |n| docx_model::is_w(n, "r"))[0];
            r.delete(&private(&x), &[target]).unwrap();
            r.finish().unwrap();
            assert_eq!(body_of(&x), want, "{name}");
        }
    }
}
