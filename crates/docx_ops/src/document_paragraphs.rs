use crate::*;
use ooxml_tree::Node;

impl Env {
    /// document_paragraphs are the paragraphs read shows of the document's
    /// body, headers, footers and notes, those in tables and text boxes
    /// included, each with its part: the body's first. A part that cannot be
    /// read is left out, as read leaves it out.
    pub(crate) fn document_paragraphs(
        &self,
    ) -> std::result::Result<Vec<(String, Node)>, gostd::Error> {
        let ws = self.work();
        let shown = docx_view::new_visibility(docx_view::View::Markup);
        let mut out = Vec::new();
        for part in ws.story_parts()? {
            let Ok(doc) = ws.tree(&part) else {
                continue;
            };
            let in_comment = |p| matches!(story_of(p), Some((STORY_COMMENT, _)));
            out.extend(
                (docx_model::XML { doc })
                    .shown_paragraphs()
                    .into_iter()
                    .filter(|&p| !in_comment(p) && shown.shown(p))
                    .map(|p| (part.clone(), p)),
            );
        }
        Ok(out)
    }

    /// paragraph_label is the address of paragraph p of part, or what else
    /// says which it is.
    pub(crate) fn paragraph_label(
        &self,
        part: &str,
        p: Node,
    ) -> std::result::Result<String, gostd::Error> {
        let ws = self.work();
        let id = match part == ws.document_part() {
            true => ws.para_id(p).map(|id| id.id).unwrap_or_default(),
            false => ws.story_address(p)?,
        };
        Ok(match id.is_empty() {
            true => format!("without an id in {}", docx_model::rooted(part)),
            false => id,
        })
    }
}
