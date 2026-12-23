use crate::*;

/// properties returns the document's core properties as read shows them
/// (only the properties the part holds; {} when it has none), noting on
/// pkg what could not be read.
pub(crate) fn properties(pkg: &docx_model::Package) -> Object {
    let (p, _, notes) = ooxml_coreprops::read(pkg.opc());
    for n in notes {
        pkg.note(&n.at, &n.reason);
    }
    p.pairs()
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.into()))
        .collect()
}
