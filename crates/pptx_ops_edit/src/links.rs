use crate::*;
use ooxml_tree::Node;
use std::collections::HashSet;
use std::rc::Rc;

/// PartRels is the text operations' access to the relationships of a
/// handle's part (it implements text.Rels): reading hyperlink targets,
/// finding or adding an external hyperlink relationship, and pruning
/// relationships nothing refers to. Every change declares the
/// relationships part, so the verifier accepts it.
#[derive(Clone)]
pub struct PartRels {
    pub(crate) w: Rc<Workspace>,
    pub(crate) part: String,
}

impl Handle {
    /// Rels returns the relationships of the handle's part.
    pub fn rels(&self) -> PartRels {
        PartRels {
            w: self.w.clone(),
            part: self.ref_.part.clone(),
        }
    }
}

/// used_ids adds to used every value of an attribute in the relationships
/// namespace on n and the elements below it.
fn used_ids(n: Node, used: &mut HashSet<String>) {
    for a in n.attrs() {
        let Some((_, local)) = a.name.split_once(':') else {
            continue;
        };
        if pptx_derive::attr_ns(n, pptx_derive::REL, local).is_some_and(|v| v == a.value) {
            used.insert(a.value.to_string());
        }
    }
    for c in n.elements_seq() {
        used_ids(c, used);
    }
}

impl PartRels {
    /// Color implements text.Ctx: the text operations compare colours as
    /// written, so no displayed value is derived here.
    pub fn color(&self, _arg0: &str, _arg1: impl Into<Option<Node>>) -> Option<String> {
        Some(String::new())
    }

    /// Link returns the target of relationship rid and whether it is
    /// external.
    pub fn link(&self, rid: &str) -> Option<(String, bool)> {
        let rel = self.w.pkg.rels(&self.part).ok()?.get(rid)?;
        let external = rel.external();
        Some((rel.target, external))
    }

    /// Hyperlink returns the id of an external hyperlink relationship of the
    /// part to target: an existing one with the same target (PowerPoint shares
    /// one relationship among the runs of a link), else a new one with the
    /// next free id and TargetMode External.
    pub fn hyperlink(&self, target: &str) -> std::result::Result<String, gostd::Error> {
        let rels = self.w.pkg.rels(&self.part)?;
        let mut base = String::new();
        for rel in rels.all() {
            let Some(i) = rel.type_.rfind('/') else {
                continue;
            };
            if ooxml_ctypes::is(&rel.type_, ooxml_ctypes::REL_HYPERLINK)
                && rel.external()
                && rel.target == target
            {
                return Ok(rel.id);
            }
            if base.is_empty() && rel.type_.starts_with("http") {
                base = rel.type_[..=i].to_string();
            }
        }
        if base.is_empty() {
            gostd::bail!(
                "{} has no relationship whose type gives the relationship namespace for a hyperlink",
                self.part
            );
        }
        self.w.declare_part(&rels.name());
        rels.add(
            &(base + ooxml_ctypes::last(ooxml_ctypes::REL_HYPERLINK)),
            target,
            true,
        )
    }

    /// Prune removes each relationship in rids that no attribute in the
    /// relationships namespace anywhere in the part refers to any more.
    pub fn prune(&self, rids: &[String]) -> std::result::Result<(), gostd::Error> {
        let doc = self.w.tree(&self.part)?;
        let mut used: HashSet<String> = HashSet::new();
        if let Some(root) = doc.root() {
            used_ids(root, &mut used);
        }
        let rels = self.w.pkg.rels(&self.part)?;
        let mut seen: HashSet<&str> = HashSet::new();
        for id in rids {
            if used.contains(id) || !seen.insert(id) {
                continue;
            }
            if rels.get(id).is_none() {
                continue;
            }
            self.w.declare_part(&rels.name());
            if !rels.remove(id) {
                gostd::bail!("could not remove relationship {id} of {}", self.part);
            }
        }
        Ok(())
    }
}
