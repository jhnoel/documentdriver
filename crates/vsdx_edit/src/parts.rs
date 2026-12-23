use crate::*;
use ooxml_tree::Node;

impl Workspace {
    /// AddPart adds a part of the given content type (a ctypes constant),
    /// declared as a whole with the content types stream, as the xlsx edit
    /// layer's AddPart does. A new page and docProps/custom.xml are added
    /// through it.
    pub fn add_part(
        &self,
        name: &str,
        data: &[u8],
        content_type: &str,
    ) -> std::result::Result<(), gostd::Error> {
        self.core.declare_part(name);
        self.core.declare_part(opc::CONTENT_TYPES_NAME);
        self.pkg
            .add_part(name, data, content_type)
            .map_err(wrap_edit)?;
        Ok(())
    }

    /// AddRel adds a relationship of relType (a ctypes constant) from source
    /// ("/" for the package) to target, relative to the source as stored,
    /// declaring the relationships part, and returns its id.
    pub fn add_rel(
        &self,
        source: &str,
        rel_type: &str,
        target: &str,
    ) -> std::result::Result<String, gostd::Error> {
        let rels = self.pkg.rels(source).map_err(wrap_edit)?;
        self.core.declare_part(&rels.name());
        rels.add(rel_type, target, false).map_err(wrap_edit)
    }

    /// RemoveRel removes relationship id from source's relationships,
    /// declaring the relationships part. A missing id is not an error.
    pub fn remove_rel(&self, source: &str, id: &str) -> std::result::Result<(), gostd::Error> {
        let rels = self.pkg.rels(source).map_err(wrap_edit)?;
        self.core.declare_part(&rels.name());
        rels.remove(id);
        Ok(())
    }

    /// DeletePart removes a part, its Override and its relationships part,
    /// declaring them.
    pub fn delete_part(&self, name: &str) -> std::result::Result<(), gostd::Error> {
        self.core.declare_part(name);
        self.core.declare_part(opc::CONTENT_TYPES_NAME);
        let rels = opc::rels_name(name);
        if self.pkg.has(&rels) {
            self.core.declare_part(&rels);
            self.pkg.delete_part(&rels).map_err(wrap_edit)?;
        }
        self.pkg.delete_part(name).map_err(wrap_edit)
    }

    /// releaseParts deletes those of the parts names, and of the parts they
    /// refer to, that nothing else in the package refers to any more
    /// (Package::only_from).
    pub(crate) fn release_parts(&self, names: &[String]) -> gostd::Result<()> {
        if names.is_empty() {
            return Ok(());
        }
        for name in self.pkg.only_from(names) {
            self.delete_part(&name)?;
        }
        Ok(())
    }

    /// ReleaseRels removes the relationships of part among ids that no
    /// element under root, the part's root, uses any more, and releases the
    /// parts they name (a picture, an embedded document). Relationships that
    /// cannot be read, a defect the drawing already has, stay as they are.
    pub fn release_rels(&self, part: &str, root: Node, ids: &[String]) -> gostd::Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let Ok(rels) = self.pkg.rels(part) else {
            return Ok(());
        };
        let used = used_rels(root);
        let mut targets = Vec::new();
        for id in ids.iter().filter(|id| !used.contains(*id)) {
            let Some(rel) = rels.get(id) else { continue };
            if !rel.external() {
                targets.extend(rels.target_part(&rel));
            }
            self.remove_rel(part, id)?;
        }
        self.release_parts(&targets)
    }
}

/// usedRels returns what the elements under n may use as a relationship
/// id: the value of every prefixed attribute, namespace
/// declarations aside (r:id is the one Visio writes).
pub(crate) fn used_rels(n: Node) -> std::collections::BTreeSet<String> {
    let mut ids = std::collections::BTreeSet::new();
    n.walk(&mut |e| {
        for a in e.attrs() {
            if a.name.split_once(':').is_some_and(|(p, _)| p != "xmlns") {
                ids.insert(a.value.to_string());
            }
        }
        true
    });
    ids
}
