use crate::*;
use gostd::path;
use ooxml_ctypes::{CT_WORDPROCESSINGML_SETTINGS, REL_SETTINGS};

/// emptySettings is a new document settings part (headers.rs
/// EMPTY_SETTINGS).
pub(crate) const EMPTY_SETTINGS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"></w:settings>";

impl Workspace {
    /// SettingsPart returns the document settings part the main document's
    /// relationships name, or "" when it has none.
    pub fn settings_part(&self) -> gostd::Result<String> {
        Ok(self
            .related_parts(REL_SETTINGS)?
            .into_iter()
            .next()
            .unwrap_or_default())
    }

    /// EnsureSettingsPart returns the document settings part, adding an empty
    /// one beside the main document (settings.xml, related and registered)
    /// when the document has none. It refuses up front, adding nothing, when
    /// the content types stream cannot register the part (opc.ErrContentTypes)
    /// or the name is taken by a part the document does not relate to. It
    /// declares what it changes.
    pub fn ensure_settings_part(&self) -> gostd::Result<String> {
        let name = self.settings_part()?;
        if !name.is_empty() {
            return Ok(name);
        }
        self.pkg.registers_types()?;
        let name = path::join(&[&path::dir(&self.doc), "settings.xml"]);
        if self.pkg.has(&name) {
            gostd::bail!("edit: {name} exists but the document does not relate to it as settings");
        }
        self.add_sibling(
            &name,
            CT_WORDPROCESSINGML_SETTINGS,
            EMPTY_SETTINGS,
            REL_SETTINGS,
        )?;
        Ok(name)
    }

    /// add_sibling adds part name, which stands beside the main document,
    /// holding empty with content type ct, and relates it from the main
    /// document by type rel, declaring what it changes.
    pub(crate) fn add_sibling(
        &self,
        name: &str,
        ct: &str,
        empty: &str,
        rel: &str,
    ) -> gostd::Result<()> {
        self.core.declare_part(name);
        self.core.declare_part(opc::CONTENT_TYPES_NAME);
        self.pkg
            .add_part(name, self.part_xml(empty).as_bytes(), ct)?;
        self.note_made(name);
        let rels = self.pkg.rels(&self.doc)?;
        self.core.declare_part(&rels.name());
        rels.add(&self.rel_type(rel), path::base(name), false)?;
        Ok(())
    }
}
