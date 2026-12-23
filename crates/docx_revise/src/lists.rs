use ooxml_tree::Node;
use std::collections::{BTreeMap, HashSet};

/// ReferencedNumIDs returns the list instances (w:numId values) the given
/// part roots reference (lists.rs referenced_num_ids, over the main
/// document and the package's other WordprocessingML parts but the
/// numbering part).
pub fn referenced_num_ids(roots: &[Node]) -> BTreeMap<String, bool> {
    let mut ids = BTreeMap::new();
    for r in roots {
        r.walk(&mut |n| {
            if docx_model::is_w(n, "numId")
                && let Some(v) = docx_model::attr(n, "val")
            {
                ids.insert(v.into(), true);
            }
            true
        });
    }
    ids
}

/// Orphaned returns the ids in before that after lacks: list instances a
/// rejection orphaned.
pub fn orphaned(
    before: &BTreeMap<String, bool>,
    after: &BTreeMap<String, bool>,
) -> BTreeMap<String, bool> {
    before
        .keys()
        .filter(|id| after.get(*id) != Some(&true))
        .map(|id| (id.clone(), true))
        .collect()
}

/// DropOrphanedLists removes from the numbering part (root is its
/// w:numbering) the list instances named in orphaned, and each abstract
/// definition they used that no instance uses any more and no numbering
/// style links (lists.rs drop_orphaned_lists): reject-all takes back the
/// definitions a rejected list change added. It returns how many elements
/// it removed.
pub fn drop_orphaned_lists(
    h: &ooxml_edit::Handle,
    root: impl Into<Option<Node>>,
    orphaned: &BTreeMap<String, bool>,
) -> std::result::Result<i64, gostd::Error> {
    let Some(root) = root.into().filter(|_| !orphaned.is_empty()) else {
        return Ok(0);
    };
    // The abstract definition list instance num uses.
    let abstract_of = |num: Node| {
        docx_model::child_w(num, "abstractNumId").and_then(|a| docx_model::attr(a, "val"))
    };
    let mut removed = 0;
    let mut abstracts = HashSet::new();
    for num in root.children() {
        if !docx_model::is_w(num, "num")
            || orphaned.get::<str>(docx_model::attr_or(num, "numId").as_ref()) != Some(&true)
        {
            continue;
        }
        abstracts.extend(abstract_of(num));
        h.remove_node(num)?;
        removed += 1;
    }
    let used: HashSet<_> = root
        .children()
        .into_iter()
        .filter(|&n| docx_model::is_w(n, "num"))
        .filter_map(abstract_of)
        .collect();
    for def in root.children() {
        if !docx_model::is_w(def, "abstractNum") {
            continue;
        }
        let linked = docx_model::child_w(def, "styleLink").is_some()
            || docx_model::child_w(def, "numStyleLink").is_some();
        if linked
            || !docx_model::attr(def, "abstractNumId")
                .is_some_and(|id| abstracts.contains(&id) && !used.contains(&id))
        {
            continue;
        }
        h.remove_node(def)?;
        removed += 1;
    }
    Ok(removed)
}
