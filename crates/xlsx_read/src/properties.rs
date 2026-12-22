use crate::*;
use std::collections::BTreeMap;

/// properties returns the workbook's core properties by key (only those
/// docProps/core.xml holds), adding a NotePart note for what cannot be
/// read.
pub(crate) fn properties(b: &Book) -> BTreeMap<String, String> {
    let (p, _, notes) = ooxml_coreprops::read(&b.pkg);
    for n in &notes {
        b.notes.add(xlsx_model::NOTE_PART, &n.at, &n.reason);
    }
    p.map().into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}
