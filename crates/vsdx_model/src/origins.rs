use crate::*;

/// maxOriginSets bounds the origin maps one walk keeps for sharing, so
/// the search in shareOrigins stays constant per object.
pub(crate) const MAX_ORIGIN_SETS: usize = 32;

impl Walker<'_> {
    /// shareOrigins makes a finished object's Origins the walk's one copy of
    /// that map when an earlier object of the page has the same origins: a
    /// page's shapes have few distinct sets, and a map per object was an
    /// eighth of BuildPage's live heap. Origins is not written after this.
    pub(crate) fn share_origins(&mut self, o: &Object) {
        let mut origins = o.origins.borrow_mut();
        if origins.is_empty() {
            return;
        }
        if let Some(have) = self.origins.iter().find(|have| **have == *origins) {
            *origins = have.clone();
        } else if self.origins.len() < MAX_ORIGIN_SETS {
            self.origins.push(origins.clone());
        }
    }
}
