use crate::*;

impl Env {
    /// document_paragraphs are the paragraphs find looks in, in its order.
    pub(crate) fn document_paragraphs(
        &self,
    ) -> std::result::Result<Vec<docx_read::Searched>, gostd::Error> {
        // Its hash is of no input: nothing here shows it.
        let doc = docx_model::new_document(&self.read_model(), [0; 32])?;
        Ok(docx_read::searched(&doc))
    }
}
