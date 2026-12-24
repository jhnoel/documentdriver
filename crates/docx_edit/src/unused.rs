use crate::*;
use gostd::path;
use ooxml_ctypes::{
    REL_COMMENTS, REL_COMMENTS_EXTENDED, REL_COMMENTS_EXTENSIBLE, REL_COMMENTS_IDS, REL_ENDNOTES,
    REL_FOOTER, REL_FOOTNOTES, REL_HEADER, REL_HYPERLINK, REL_IMAGE, REL_SETTINGS,
};
use ooxml_tree::{Document, Kind, Node};
use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

// Parts and relationships a plan made and no longer uses.
//
// A plan whose operations make something and remove it again writes
// nothing (docs/contract.md §4). Operations remove the content they
// delete (a comment's records, a header's reference, a hyperlink) but
// leave the parts and relationships they added for it, which a later
// operation of the plan may still use. DropUnused, run once after the
// last operation, removes those this plan added that nothing uses any
// more; what the input had is never touched, used or not.

/// idTypes are the relationship types a source part names by id (r:id,
/// r:embed): a relationship of one of them that no attribute of its
/// source holds is unused.
pub(crate) static ID_TYPES: &[&str] = &[REL_HEADER, REL_FOOTER, REL_HYPERLINK, REL_IMAGE];

/// emptyTypes are the relationship types a source relates by type alone:
/// a part this plan made through one is unused when its root holds no
/// element (a comment part whose comments were deleted, a settings part
/// whose setting was turned off again).
pub(crate) static EMPTY_TYPES: &[&str] = &[
    REL_COMMENTS,
    REL_COMMENTS_EXTENDED,
    REL_COMMENTS_IDS,
    REL_COMMENTS_EXTENSIBLE,
    REL_SETTINGS,
];

/// notesTypes are the notes relationship types: a notes part this plan
/// made is unused when its root holds only the separator notes it was
/// made with (DropUnreferencedNotes removed its notes), and the
/// settings' note properties made with it go too.
pub(crate) static NOTES_TYPES: &[&str] = &[REL_FOOTNOTES, REL_ENDNOTES];

/// isType reports whether relationship type t is one of types.
pub(crate) fn is_type(t: &str, types: &[&str]) -> bool {
    types.iter().any(|want| ooxml_ctypes::is(t, want))
}

/// DeclaredRels is a declared part's name, its relationships and the part
/// that holds them.
type DeclaredRels = (String, Rc<opc::Rels>, Rc<opc::Part>);

impl Workspace {
    /// noteMade records part name as one this plan added.
    pub(crate) fn note_made(&self, name: &str) {
        self.made.borrow_mut().insert(plan::part_key(name));
    }

    /// is_made reports whether part name is one this plan added.
    pub(crate) fn is_made(&self, name: &str) -> bool {
        self.made.borrow().contains(&plan::part_key(name))
    }

    /// declared_rels returns, for the part with key, its source part's name,
    /// relationships and itself, when it is the relationships part of a part
    /// the package holds.
    pub(crate) fn declared_rels(&self, key: &str) -> gostd::Result<Option<DeclaredRels>> {
        if !key.ends_with(".rels") || !self.pkg.has(key) {
            return Ok(None);
        }
        let pt = self.pkg.part(key)?;
        let source = rels_source(&pt.name());
        if source.is_empty() || !self.pkg.has(&source) {
            return Ok(None);
        }
        let rels = self.pkg.rels(&source)?;
        Ok(Some((source, rels, pt)))
    }

    /// DropUnused removes the relationships this plan added that are unused
    /// (see idTypes and emptyTypes), and each part this plan added that is
    /// then no relationship's target, with the relationships part it has
    /// (and, the same way, the parts only it related). It runs after the
    /// last operation, before the changed parts are compared: a plan that
    /// made a comment, a header or a hyperlink and deleted it again then
    /// changes nothing. It declares what it changes.
    pub fn drop_unused(&self) -> gostd::Result<()> {
        self.drop_released()?;
        while self.drop_unused_once()? {}
        self.drop_empty_new_rels()
    }

    /// dropEmptyNewRels deletes each relationships part this plan added
    /// that no relationship is left in (the main document had none until a
    /// comment was added and deleted again).
    pub(crate) fn drop_empty_new_rels(&self) -> gostd::Result<()> {
        for key in self.core.declared().parts() {
            let Some((_, rels, pt)) = self.declared_rels(&key)? else {
                continue;
            };
            if !rels.all().is_empty() {
                continue;
            }
            if pt.original_rc()?.is_some() {
                continue; // the input's, though empty: it stays
            }
            self.core.declare_part(opc::CONTENT_TYPES_NAME);
            self.pkg.delete_part(&pt.name())?;
        }
        Ok(())
    }

    /// dropUnusedOnce is one pass of DropUnused over the relationships parts
    /// the plan declared; it reports whether it removed anything.
    pub(crate) fn drop_unused_once(&self) -> gostd::Result<bool> {
        let mut dropped = false;
        for key in self.core.declared().parts() {
            let Some((source, rels, pt)) = self.declared_rels(&key)? else {
                continue;
            };
            for rel in self.unused_rels(&source, &rels, &pt)? {
                rels.remove(&rel.id);
                dropped = true;
                if is_type(&rel.type_, NOTES_TYPES) {
                    self.drop_implied_note_props(&rel.type_)?;
                }
                if rel.external() {
                    continue;
                }
                let Ok(target) = rels.target_part(&rel) else {
                    continue;
                };
                if !self.is_made(&target) || !self.pkg.has(&target) {
                    continue;
                }
                if !self.targeted(&target)? {
                    self.drop_part(&target, &|t| Ok(self.is_made(t) && !self.targeted(t)?))?;
                }
            }
        }
        Ok(dropped)
    }

    /// unusedRels returns the relationships of source that this plan added
    /// (their elements are not in the relationships part's input bytes) and
    /// that are unused. A part of source's that cannot be read keeps them.
    pub(crate) fn unused_rels(
        &self,
        source: &str,
        rels: &opc::Rels,
        pt: &opc::Part,
    ) -> gostd::Result<Vec<opc::Relationship>> {
        let doc = pt.tree()?;
        let mut added = Vec::new();
        let mut ids = HashMap::new();
        let stored = rel_elements(doc);
        for rel in rels.all() {
            if stored
                .get(&*rel.id)
                .is_some_and(|e| e.span_in(doc).is_some())
            {
                continue; // the input's
            }
            if is_type(&rel.type_, ID_TYPES) {
                ids.insert(rel.id.clone(), false);
            }
            added.push(rel);
        }
        if added.is_empty() {
            return Ok(added);
        }
        if !ids.is_empty() {
            mark_referenced(self.tree(source)?.node(), &mut ids);
        }
        let mut out = Vec::new();
        for rel in added {
            if is_type(&rel.type_, ID_TYPES) {
                if !ids.get(&rel.id).copied().unwrap_or(false) {
                    out.push(rel);
                }
                continue;
            }
            let notes = is_type(&rel.type_, NOTES_TYPES);
            if !(is_type(&rel.type_, EMPTY_TYPES) || notes) || rel.external() {
                continue;
            }
            let Ok(target) = rels.target_part(&rel) else {
                continue;
            };
            if !self.is_made(&target) || !self.pkg.has(&target) {
                continue;
            }
            // not well formed: kept, and the gate refuses it
            let Ok(t) = self.tree(&target) else { continue };
            let Some(root) = t.root() else { continue };
            if !root.has_elements() || notes && only_separators(root) {
                out.push(rel);
            }
        }
        Ok(out)
    }
}

/// relElements returns the elements of the relationships document doc by
/// their Id, the first of each.
pub(crate) fn rel_elements(doc: Document) -> HashMap<Cow<'static, str>, Node> {
    let mut out = HashMap::new();
    for e in doc.root().into_iter().flat_map(Node::elements_seq) {
        out.entry(e.attr("Id").unwrap_or_default()).or_insert(e);
    }
    out
}

/// markReferenced sets ids[v] for each attribute value v under n that is
/// a key of ids: a relationship id the part names, in any attribute (a
/// value that only looks like the id keeps the relationship, which is
/// the safe side).
pub(crate) fn mark_referenced(n: Node, ids: &mut HashMap<String, bool>) {
    n.walk(&mut |e| {
        if e.kind() != Kind::ElementNode && e.kind() != Kind::DocumentNode {
            return false;
        }
        for (_, v) in e.attrs_seq() {
            if let Some(used) = ids.get_mut(&*v) {
                *used = true;
            }
        }
        true
    });
}

impl Workspace {
    /// targeted reports whether any relationship of a part the plan declared
    /// still targets part name.
    pub(crate) fn targeted(&self, name: &str) -> gostd::Result<bool> {
        let key = plan::part_key(name);
        for k in self.core.declared().parts() {
            let Some((_, rels, _)) = self.declared_rels(&k)? else {
                continue;
            };
            let hit = |rel: &opc::Relationship| {
                !rel.external()
                    && rels
                        .target_part(rel)
                        .is_ok_and(|t| plan::part_key(&t) == key)
            };
            if rels.all().iter().any(hit) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// dropPart deletes part name with its relationships part, and then each
    /// part it related that goes now holds of (a header's picture that
    /// nothing else shows). It declares what it changes.
    pub(crate) fn drop_part(
        &self,
        name: &str,
        goes: &dyn Fn(&str) -> gostd::Result<bool>,
    ) -> gostd::Result<()> {
        let rels = self.pkg.rels(name)?;
        let internal = rels.all().into_iter().filter(|rel| !rel.external());
        let related: Vec<String> = internal
            .filter_map(|rel| rels.target_part(&rel).ok())
            .collect();
        self.core.declare_part(name);
        self.core.declare_part(opc::CONTENT_TYPES_NAME);
        self.pkg.delete_part(name)?;
        let rels_name = opc::rels_name(name);
        if self.pkg.has(&rels_name) {
            self.core.declare_part(&rels_name);
            self.pkg.delete_part(&rels_name)?;
        }
        for t in related {
            if self.pkg.has(&t) && goes(&t)? {
                self.drop_part(&t, goes)?;
            }
        }
        Ok(())
    }
}

/// relsSource returns the source part of relationships part name
/// ("/word/_rels/document.xml.rels" is "/word/document.xml's"), or ""
/// for the package's own relationships or a name that is not one.
pub(crate) fn rels_source(name: &str) -> String {
    let (dir, file) = path::split(name);
    match (dir.strip_suffix("_rels/"), file.strip_suffix(".rels")) {
        (Some(parent), Some(base)) if !base.is_empty() => format!("{parent}{base}"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rels_source_names_the_part() {
        for (name, want) in [
            ("/word/_rels/document.xml.rels", "/word/document.xml"),
            ("/_rels/item.xml.rels", "/item.xml"),
            ("/_rels/.rels", ""),
            ("/word/document.xml.rels", ""),
            ("/word/_rels/document.xml", ""),
        ] {
            assert_eq!(rels_source(name), want, "rels_source({name})");
        }
    }
}
