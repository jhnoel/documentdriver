use crate::*;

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

    /// DeletePart removes a part and its Override, declaring both.
    pub fn delete_part(&self, name: &str) -> std::result::Result<(), gostd::Error> {
        self.core.declare_part(name);
        self.core.declare_part(opc::CONTENT_TYPES_NAME);
        self.pkg.delete_part(name).map_err(wrap_edit)
    }
}
