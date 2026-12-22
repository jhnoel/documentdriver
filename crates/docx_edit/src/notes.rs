use crate::*;

impl Workspace {
    /// NotesPart returns the main document's notes part of relationship type
    /// rel (ctypes.RelFootnotes or ctypes.RelEndnotes: the first part its
    /// relationships of that type name that the package holds), and false
    /// when it has none.
    pub fn notes_part(&self, rel: &str) -> gostd::Result<Option<String>> {
        Ok(self.related_parts(rel)?.into_iter().next())
    }

    /// MissingNotesPart returns an *UnreadablePartError when the main
    /// document has a relationship of type rel whose part the package does
    /// not hold, and nil otherwise: adding a notes part beside it would add
    /// a second relationship of the type, a new defect, so the notes part is
    /// the operation's unreadable target.
    pub fn missing_notes_part(&self, rel: &str) -> gostd::Result<()> {
        let rels = self.pkg.rels(&self.doc)?;
        for r in rels.all() {
            if r.external() || !ooxml_ctypes::is(&r.type_, rel) {
                continue;
            }
            if let Ok(name) = rels.target_part(&r) {
                if !self.pkg.has(&name) {
                    let why = "is missing, though the main document's relationships name it".into();
                    return Err(gostd::Error::of(UnreadablePartError { part: name, why }));
                }
            }
        }
        Ok(())
    }
}
