use crate::*;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// RevisionNumber is the number read shows the kth listed revision (k
/// from 1) with the stored w:id id under (docs/contract.md, section 6;
/// ruling B46): the id for the first, "id~k" for each later one, as a
/// repeated paragraph id is numbered.
pub fn revision_number(id: &str, k: i64) -> String {
    if k <= 1 {
        return id.to_string();
    }
    format!("{id}~{k}")
}

/// RevisionNumbers are the numbers of the revisions whose id an earlier
/// listed revision holds: the kth with an id (k from 2) maps to "id~k".
/// A revision it does not hold is shown under its stored id. Nil when no
/// listed id repeats.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RevisionNumbers(pub HashMap<Node, String>);

impl RevisionNumbers {
    /// Of returns the number read shows revision rev under.
    pub fn of(&self, rev: impl Into<Option<Node>>) -> String {
        let rev = rev.into();
        match rev.and_then(|rev| self.0.get(&rev)) {
            Some(v) => v.clone(),
            None => docx_model::attr_or(rev, "id").into_owned(),
        }
    }
}

/// numberRevisions numbers revs, read --kind revisions' list in order:
/// the first revision with an id keeps it, the kth after it is "id~k".
/// It returns nil when no id repeats.
pub(crate) fn number_revisions(revs: &[Node]) -> RevisionNumbers {
    let mut seen = HashMap::new();
    let mut out = RevisionNumbers::default();
    for &rev in revs {
        let id = docx_model::attr_or(rev, "id");
        let k = seen.entry(id.clone()).or_insert(0);
        *k += 1;
        if *k > 1 {
            out.0.insert(rev, revision_number(&id, *k));
        }
    }
    out
}

/// storyRevisions lists, in read --kind revisions' order, the revisions
/// of the main document x and of the header and footer parts the
/// sections use (ChromePartNames), read with part: per part
/// revise.Revisions, the one walk the list and the revision address
/// resolver share.
pub(crate) fn story_revisions(
    pkg: &docx_model::Package,
    x: &docx_model::XML,
    part: &mut dyn FnMut(&str) -> Option<Rc<docx_model::XML>>,
) -> Vec<Node> {
    let mut out = docx_revise::scope(x)
        .map(docx_revise::revisions)
        .unwrap_or_default();
    for name in chrome_part_names(pkg, x) {
        if let Some(root) = part(&name).and_then(|px| px.root()) {
            out.extend(docx_revise::revisions(root));
        }
    }
    out
}

/// noteRevisions lists the revisions of the footnotes and endnotes parts,
/// read with part, in read --kind revisions' order (each part's
/// revise.Revisions from its root), keeping those keep accepts.
pub(crate) fn note_revisions(
    part: &mut dyn FnMut(&str) -> Option<Rc<docx_model::XML>>,
    keep: &mut dyn FnMut(Node) -> bool,
) -> Vec<Node> {
    let roots = [FOOTNOTES_PART, ENDNOTES_PART]
        .into_iter()
        .filter_map(|name| part(name)?.root());
    let mut out: Vec<Node> = roots.flat_map(docx_revise::revisions).collect();
    out.retain(|&rev| keep(rev));
    out
}

/// StoryRevisionNumbers numbers the revisions of the body and of the
/// header and footer parts the sections use, as read's markup shows them
/// when the footnotes and endnotes hold no revision (with note revisions,
/// NotesShownOf's Number). Nil when no id repeats.
pub fn story_revision_numbers(
    pkg: &docx_model::Package,
    x: &Rc<docx_model::XML>,
) -> RevisionNumbers {
    let mut xs = vec![x.clone()];
    xs.extend(parts_of(
        &mut |name| pkg.part(name),
        &chrome_part_names(pkg, x),
    ));
    if !ids_repeat(&xs) {
        return RevisionNumbers::default();
    }
    number_revisions(&story_revisions(pkg, x, &mut |name| pkg.part(name)))
}

/// partsOf returns the parsed parts of names that part finds.
pub(crate) fn parts_of(
    part: &mut dyn FnMut(&str) -> Option<Rc<docx_model::XML>>,
    names: &[impl AsRef<str>],
) -> Vec<Rc<docx_model::XML>> {
    names
        .iter()
        .filter_map(|name| part(name.as_ref()))
        .collect()
}

/// idsRepeat reports whether two revision-like elements of xs (an
/// insertion, deletion or move wrapper, a cell mark, or an element whose
/// local name ends in "Change") carry the same w:id: a cheap test, over a superset
/// of the listed revisions, that numbering can find no repeat when it is
/// false. One walk of each tree; no list of paragraphs is built.
pub(crate) fn ids_repeat(xs: &[Rc<docx_model::XML>]) -> bool {
    let mut seen = HashSet::new();
    let mut repeat = false;
    for root in xs.iter().filter_map(|x| x.root()) {
        root.walk(&mut |n| {
            let revision = docx_model::is_element(n)
                && (docx_model::is_rev_ins(n)
                    || docx_model::is_rev_del(n)
                    || n.local().ends_with("Change")
                    || n.local().starts_with("cell"));
            if revision && let Some(id) = docx_model::attr(n, "id") {
                repeat = repeat || !seen.insert(id);
            }
            !repeat
        });
        if repeat {
            return true;
        }
    }
    false
}

impl Renderer {
    /// revisionNumbers returns the numbers the markup shows revisions under
    /// (ruling B46): read --kind revisions' list (the body, the header and
    /// footer parts the sections use, then the revisions inside the
    /// footnotes and endnotes the asides show) numbered by numberRevisions.
    /// It is nil, after one walk of those parts, when no id repeats; it
    /// renders the document once more (to learn which notes are shown) only
    /// when a note revision's id repeats.
    pub(crate) fn revision_numbers(&self, ids: &ParaIDs) -> RevisionNumbers {
        let part = &mut |name: &str| self.part(name);
        let mut parts = vec![self.main.clone()];
        parts.extend(parts_of(part, &chrome_part_names(&self.pkg, &self.main)));
        parts.extend(parts_of(part, &[FOOTNOTES_PART, ENDNOTES_PART]));
        if !ids_repeat(&parts) {
            return RevisionNumbers::default();
        }
        let mut revs = story_revisions(&self.pkg, &self.main, part);
        let mut notes = note_revisions(part, &mut |_| true);
        if notes.is_empty() || !ids_repeat_in(&revs, &notes) {
            return number_revisions(&revs);
        }
        let opt = Options {
            stories_once: true, // as in NotesShownOf
            ..self.opt.clone()
        };
        let pre = new_renderer(
            &self.doc,
            &self.main,
            self.view,
            &opt,
            self.overlay.clone(),
            self.agent,
        );
        pre.numbers_decided.set(true);
        let shown = notes_shown(Some(&pre.render_parts(ids, None)));
        if let Some(err) = pre.err.take() {
            *self.err.borrow_mut() = Some(err);
            return RevisionNumbers::default();
        }
        notes.retain(|&rev| shown.holds(rev));
        revs.append(&mut notes);
        number_revisions(&revs)
    }
}

/// idsRepeatIn reports whether a revision of notes repeats the id of a
/// revision of stories or of another of notes: whether the notes' numbers
/// depend on which notes are shown.
pub(crate) fn ids_repeat_in(stories: &[Node], notes: &[Node]) -> bool {
    let id = |&rev: &Node| docx_model::attr_or(rev, "id");
    let mut seen: HashSet<_> = stories.iter().map(id).collect();
    notes.iter().map(id).any(|id| !seen.insert(id))
}

impl Renderer {
    /// number is the escaped number revision rev shows in the markup
    /// (RevisionNumbers.Of over the render's numbers).
    pub(crate) fn number(&self, rev: impl Into<Option<Node>>) -> String {
        let numbers = self.numbers.borrow().clone();
        escape_attr(&numbers.of(rev)).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_are_numbered() {
        assert_eq!(revision_number("7", 1), "7");
        assert_eq!(revision_number("7", 3), "7~3");
        let x = docx_model::parse_xml(
            br#"<w:p xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:ins w:id="1"/><w:del w:id="2"/><w:ins w:id="1"/><w:del w:id="1"/></w:p>"#,
        )
        .unwrap();
        let revs: Vec<Node> = x.root().unwrap().children_seq().collect();
        let numbers = number_revisions(&revs);
        let shown: Vec<String> = revs.iter().map(|&rev| numbers.of(rev)).collect();
        assert_eq!(shown, ["1", "2", "1~2", "1~3"]);
        assert_eq!(numbers.0.len(), 2);
        assert!(ids_repeat(&[x]));
        assert!(!ids_repeat_in(&revs[..1], &revs[1..2]));
        assert!(ids_repeat_in(&revs[..1], &revs[2..]));
    }
}
