use crate::*;
use ooxml_tree::Node;

/// PropertyBag returns n's property container name (w:pPr, w:rPr, ...).
/// With original, a tracked property change's snapshot (w:pPrChange/w:pPr)
/// stands in for it, and a change without a snapshot gives nil.
pub fn property_bag(n: Node, name: &str, original: bool) -> Option<Node> {
    let p = child_w(n, name)?;
    if original {
        // The change's name is matched in two parts: no string is built.
        let change = p
            .children_seq()
            .find(|&c| c.local().strip_suffix("Change") == Some(name) && is_w(c, c.local()));
        if let Some(change) = change {
            return child_w(change, name);
        }
    }
    Some(p)
}

impl Package {
    /// StylesPartName is the styles part beside the main document part.
    pub fn styles_part_name(&self) -> String {
        self.sibling_part("styles.xml")
    }

    /// SettingsPartName is the settings part beside the main document part
    /// ("word/settings.xml" for "word/document.xml").
    pub fn settings_part_name(&self) -> String {
        self.sibling_part("settings.xml")
    }
}
