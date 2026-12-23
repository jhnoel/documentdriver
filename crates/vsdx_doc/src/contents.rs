use crate::*;
use gostd::{bail, errorf};

impl Document {
    /// PageContents parses the page's part and returns its tree; it is not
    /// kept, and the part's cached bytes are dropped (Part.Forget) once
    /// parsed. A missing or malformed part is an error the caller turns into
    /// unreadable_target. Chunk D2.
    pub fn page_contents(
        &self,
        e: Option<&PageEntry>,
    ) -> std::result::Result<ooxml_tree::Document, gostd::Error> {
        let (Some(pkg), Some(e)) = (&self.pkg, e) else {
            bail!("vsdx: no page contents");
        };
        if e.part.is_empty() {
            bail!("vsdx: {} has no part", vsdx_vsd::page_id(e.id, 1));
        }
        let doc = self.load_contents(&e.part, vsdx_vsd::ELEM_PAGE_CONTENTS)?;
        if let Ok(pt) = pkg.part(&e.part) {
            pt.forget();
        }
        Ok(doc)
    }

    /// MasterContents returns the master's parsed contents, parsing on first
    /// use and keeping the tree for later pages. Chunk D2.
    pub fn master_contents(
        &self,
        id: u32,
    ) -> std::result::Result<ooxml_tree::Document, gostd::Error> {
        if let Some(doc) = self.masters_.borrow().get(&id) {
            return Ok(*doc);
        }
        let part = self
            .masters
            .borrow()
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.part.clone());
        let Some(part) = part.filter(|_| self.pkg.is_some()) else {
            bail!("vsdx: {}: no such master", vsdx_vsd::master_id(id));
        };
        if part.is_empty() {
            bail!("vsdx: {} has no part", vsdx_vsd::master_id(id));
        }
        let doc = self.load_contents(&part, vsdx_vsd::ELEM_MASTER_CONTENTS)?;
        self.masters_.borrow_mut().insert(id, doc);
        Ok(doc)
    }

    /// loadContents parses the part at part with partTree and reports an
    /// error when its root is not local in a Visio main namespace.
    pub(crate) fn load_contents(
        &self,
        part: &str,
        local: &str,
    ) -> std::result::Result<ooxml_tree::Document, gostd::Error> {
        let doc = part_tree(self.package()?, part)
            .map_err(|err| errorf!(wrap err; "vsdx: {part}: {err}"))?;
        if !is_main(doc.root(), local) {
            bail!("vsdx: {part} is not a {local} part");
        }
        Ok(doc)
    }
}
