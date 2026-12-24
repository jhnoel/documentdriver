//! What paragraph.split and paragraph.join share.
use crate::*;
use ooxml_tree::Node;

impl Env {
    /// break_paragraph is story_paragraph for an operation op on a paragraph
    /// break. Such an operation adds or removes a paragraph, so it takes
    /// what paragraph.delete takes: a paragraph of the body, a header or a
    /// footer, or of a table cell there.
    pub(crate) fn break_paragraph(
        &self,
        at: &ParagraphAddress,
        op: &str,
    ) -> std::result::Result<(String, Node, String), gostd::Error> {
        let (part, p, id) = self.story_paragraph(at, STORY_CHROME, op)?;
        let mut root = p;
        while let Some(up) = root.parent() {
            root = up;
        }
        if !top_level(p, root) {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "blocked in paragraph {id}: {op} takes paragraphs of the body, headers and footers and of their table cells; this one is in a text box, a content control or another embedded object"
                ),
            ));
        }
        Ok((part, p, id))
    }
}
