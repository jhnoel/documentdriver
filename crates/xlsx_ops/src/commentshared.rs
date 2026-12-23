use crate::*;

impl CommentState {
    /// refuse_shared is unreadable_target at at when a source other than
    /// the sheet has a relationship to one of parts (the parts an op is
    /// about to change, "" for none): another sheet shows the same comments
    /// or shapes, and an edit for one would change or remove the other's.
    pub(crate) fn refuse_shared(&self, parts: &[&str]) -> std::result::Result<(), gostd::Error> {
        for p in parts {
            if !p.is_empty() && self.s.part_shared(p).map_err(link_rels_err)? {
                return Err(unreadable_comments(
                    &self.s,
                    format!("the part {p} belongs to another sheet too"),
                ));
            }
        }
        Ok(())
    }
}
