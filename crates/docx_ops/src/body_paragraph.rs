use crate::*;
use ooxml_tree::Node;

impl Env {
    /// bodyParagraph resolves a paragraph address for operation op, which
    /// edits paragraphs of the main document only (env.paragraph). An address
    /// read shows for a paragraph of another story (a header, footer,
    /// footnote, endnote or comment, which textParagraph finds) is refused by
    /// name, operation_failed at at naming the part, never not_found; an
    /// address found nowhere keeps env.paragraph's not_found.
    pub(crate) fn body_paragraph(
        &self,
        at: &ParagraphAddress,
        op: &str,
    ) -> std::result::Result<(Node, String), gostd::Error> {
        let err = match self.paragraph(at) {
            Ok(found) => return Ok(found),
            Err(err) => err,
        };
        if let Ok((part, _, id)) = self.text_paragraph(at)
            && part != self.work().document_part()
        {
            let story = part.strip_prefix('/').unwrap_or(&part);
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "paragraph {id} is in {story}; {op} takes paragraphs of the main document only"
                ),
            ));
        }
        Err(err)
    }
}
