use crate::*;
use gostd::{bail, errorf};

impl Document {
    /// PageBytes returns the page part's original bytes as a string, and
    /// drops the part's cached bytes (Part.Forget as PageContents does) so
    /// a caller that visits pages one at a time holds one page's bytes at a
    /// time. The returned string stays valid after the part is forgotten:
    /// it is the part's own text, not a copy.
    /// A page with no part, or a part with no original bytes, is an error
    /// the caller turns into unreadable_target. Chunk RM2.
    pub fn page_bytes(
        &self,
        e: Option<&PageEntry>,
    ) -> std::result::Result<&'static str, gostd::Error> {
        let (Some(pkg), Some(e)) = (&self.pkg, e) else {
            bail!("vsdx: no page contents");
        };
        let part = &e.part;
        if part.is_empty() {
            bail!("vsdx: {} has no part", vsdx_vsd::page_id(e.id, 1));
        }
        let pt = pkg
            .part(part)
            .map_err(|err| errorf!(wrap err; "vsdx: {part}: {err}"))?;
        let Some(s) =
            original_text(pt.as_ref()).map_err(|err| errorf!(wrap err; "vsdx: {part}: {err}"))?
        else {
            bail!("vsdx: {part} has no original bytes");
        };
        pt.forget();
        Ok(s)
    }
}
