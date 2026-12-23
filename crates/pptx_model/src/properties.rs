use crate::*;

impl Deck {
    /// Properties returns the deck's core properties (coreprops.Read), by
    /// key: only the properties docProps/core.xml holds, empty when the deck
    /// has none. Core properties that cannot be read, or a property that
    /// cannot be read on its own, are left out with an omission whose Prop is
    /// the part name as the summary shows parts (/docProps/core.xml, or
    /// /_rels/.rels when the package relationships do not locate one part).
    pub fn properties(&self) -> (std::collections::BTreeMap<String, String>, Vec<Omission>) {
        let (p, _, notes) = ooxml_coreprops::read(&self.pkg);
        let om = notes
            .into_iter()
            .map(|n| Omission {
                prop: format!("/{}", n.at),
                reason: n.reason.into(),
            })
            .collect();
        (
            p.map()
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
            om,
        )
    }
}
