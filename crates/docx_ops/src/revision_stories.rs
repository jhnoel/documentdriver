use crate::*;

impl Env {
    /// revisionStoryParts lists the parts other than the main document that a
    /// revision operation's all covers (docs/contract.md, section 3: the same
    /// stories for revision.accept, revision.reject and
    /// revision.convert_to_formatting): the header and footer parts the
    /// sections of x use (view.ChromePartNames), then the footnotes and
    /// endnotes parts, each once.
    pub(crate) fn revision_story_parts(
        &self,
        snap: &docx_model::Package,
        x: &docx_model::XML,
    ) -> std::result::Result<Vec<String>, gostd::Error> {
        let mut parts = docx_view::chrome_part_names(snap, x);
        for rel in [ooxml_ctypes::REL_FOOTNOTES, ooxml_ctypes::REL_ENDNOTES] {
            if let Some(part) = self.work().notes_part(rel)?
                && !parts.contains(&part)
            {
                parts.push(part);
            }
        }
        Ok(parts)
    }
}
