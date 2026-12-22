use crate::*;
use std::rc::Rc;

impl Sheet {
    /// Without returns a copy of s that does not store the cell at k: the
    /// sheet as it would be with that one cell removed, its other cells,
    /// rows and deletions as they are. s is not changed; the copy shares
    /// nothing it could change in s. It returns s itself when s stores no
    /// cell at k.
    pub fn without(self: &Rc<Self>, k: &Key) -> Option<Rc<Sheet>> {
        if self.cell(k).is_none() {
            return Some(self.clone());
        }
        let mut out = Sheet::clone(self);
        out.entries.retain(|e| e.key != *k);
        (out.tags, out.present) = Default::default();
        for i in 0..out.entries.len() {
            out.push_tag(out.entries[i].key.tag());
        }
        if let Some(cells) = &mut out.cells {
            *cells = out
                .entries
                .iter()
                .enumerate()
                .map(|(i, e)| (e.key.clone(), i))
                .collect();
        }
        Some(Rc::new(out))
    }
}
