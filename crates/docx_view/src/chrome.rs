use crate::*;
use ooxml_tree::Node;
use std::collections::HashSet;

/// slotKinds is the canonical order of a scope's header or footer slots.
pub(crate) static SLOT_KINDS: [&str; 3] = ["default", "first", "even"];

/// ChromeSlot is one header or footer a section uses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChromeSlot {
    /// "hdr" or "ftr"
    pub scope: String,
    /// default, first or even
    pub kind: String,
    pub part: String,
    /// Explicit is set when the section's w:sectPr names the slot itself
    /// rather than inheriting it from an earlier section.
    pub explicit: bool,
}

/// ChromeSection is one section's title-page flag and header and footer
/// slots, in canonical order (headers default, first, even, then footers).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChromeSection {
    /// 1-based
    pub n: i64,
    pub title_page: bool,
    pub slots: Vec<ChromeSlot>,
}

/// ChromeMap walks the body's sections and resolves their header and footer
/// relationships (docxdriver's html/chrome.rs chrome_map). Each of the six
/// slot chains carries forward to later sections until a section names its
/// own; a reference that does not resolve to a part clears its chain.
pub fn chrome_map(pkg: &docx_model::Package, x: &docx_model::XML) -> Vec<ChromeSection> {
    if x.body().is_none() {
        return Vec::new();
    }
    let rels = pkg.rel_targets();
    let main = pkg.document_part_name();
    let mut chains: [[Option<String>; 3]; 2] = Default::default();
    let scopes = [("hdr", "headerReference"), ("ftr", "footerReference")];
    let mut out = Vec::new();
    for sect in sect_pr_nodes(x) {
        let title_page = on_off(docx_model::child_w(sect, "titlePg"));
        let mut s = ChromeSection {
            n: out.len() as i64 + 1,
            title_page,
            slots: Vec::new(),
        };
        for ((scope, reference), chains) in scopes.iter().zip(&mut chains) {
            for (kind, chain) in SLOT_KINDS.iter().zip(chains) {
                let own = sect.children_seq().find(|&r| {
                    docx_model::is_w(r, reference)
                        && docx_model::attr(r, "type").map_or(*kind == "default", |t| t == *kind)
                });
                if let Some(r) = own {
                    let target = docx_model::attr(r, "id").and_then(|id| rels.get(&*id));
                    let part = target.map(|target| docx_model::resolve_rel_target(&main, target));
                    *chain = part.filter(|part| pkg.has(part));
                }
                if let Some(part) = chain {
                    s.slots.push(ChromeSlot {
                        scope: scope.to_string(),
                        kind: kind.to_string(),
                        part: part.clone(),
                        explicit: own.is_some(),
                    });
                }
            }
        }
        out.push(s);
    }
    out
}

/// onOff reports whether an on/off element is present and not turned off.
pub(crate) fn on_off(n: impl Into<Option<Node>>) -> bool {
    n.into()
        .is_some_and(|n| docx_model::attr(n, "val").is_none_or(|v| !is_off(&v)))
}

/// ChromePartNames is every header and footer part the sections use, each
/// once, in section and slot order.
pub fn chrome_part_names(pkg: &docx_model::Package, x: &docx_model::XML) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut parts = Vec::new();
    for slot in chrome_map(pkg, x).into_iter().flat_map(|s| s.slots) {
        if !seen.contains(&slot.part) {
            seen.insert(slot.part.clone());
            parts.push(slot.part);
        }
    }
    parts
}

/// SectPrNodes returns every w:sectPr of the body's sections in order: those
/// body blocks carry, then a final body-level one.
pub fn sect_pr_nodes(x: &docx_model::XML) -> Vec<Node> {
    let Some(body) = x.body() else {
        return Vec::new();
    };
    let own = |c: Node| {
        if docx_model::is_w(c, "sectPr") {
            Some(c)
        } else {
            docx_model::find_sect_pr(c)
        }
    };
    effective_story_children(body, &["p", "tbl", "sectPr"])
        .into_iter()
        .filter_map(own)
        .collect()
}
