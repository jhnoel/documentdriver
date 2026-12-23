use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

impl Env {
    /// document_paragraphs are the paragraphs find looks in, in its order,
    /// each with its part.
    pub(crate) fn document_paragraphs(
        &self,
    ) -> std::result::Result<Vec<(Rc<str>, Node)>, gostd::Error> {
        // Its hash is of no input: nothing here shows it.
        let doc = docx_model::new_document(&self.read_model(), [0; 32])?;
        Ok(docx_read::searched(&doc))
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
