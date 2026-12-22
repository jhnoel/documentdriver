use crate::*;
use gostd::Result;
use pptx_ops_edit as edit;
use std::collections::{BTreeMap, HashSet};

impl Tx {
    /// ObjectCopies returns, for slide (an address such as slide3), every
    /// object the plan created there that is still on the slide, its address
    /// (slide3/s1001) mapped to the address of the object on the same slide
    /// it was copied from, or to "" when it is not a copy of one
    /// (edit.Workspace.CreatedObjects). On a slide slide.duplicate made,
    /// that source is an object of the copy, which SlideCopies maps on to
    /// its own source.
    pub fn object_copies(&self, slide: &str) -> Result<BTreeMap<String, String>> {
        let part = self.slide_part(slide)?;
        let name = edit::slide_name(&part);
        let mut out = BTreeMap::new();
        for (c, s) in self.ws.created_objects(&part)? {
            let source = if s.is_zero() {
                String::new()
            } else {
                format!("{name}/{}", s.short())
            };
            out.insert(format!("{name}/{}", c.short()), source);
        }
        Ok(out)
    }
}

/// SlideCopy is a slide slide.duplicate made that is still in the deck:
/// its address, and the slide id (p:sldId@id) by which the input's
/// slide list names the slide it was copied from, followed through
/// copies of copies.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideCopy {
    pub slide: String,
    pub source_id: String,
}

impl Tx {
    /// SlideCopies returns the slides slide.duplicate made that are still in
    /// the slide list, in list order, each with its input source's slide
    /// id: the edit core's provenance of the copied p:sldId entry. The id is
    /// the input's, so the caller resolves it against the input deck, where
    /// the source still is even if a later operation deleted it (a detached
    /// entry no longer resolves its r:id prefix). An entry whose source has
    /// no id is left out.
    pub fn slide_copies(&self) -> Result<Vec<SlideCopy>> {
        let created = self.created_slides.borrow().clone();
        if created.is_empty() {
            return Ok(Vec::new());
        }
        let pres = self.ws.presentation()?;
        let prels = self.pkg.rels(&pres)?;
        let doc = self.ws.core().tree(&pres)?;
        let made: HashSet<String> = created.iter().map(|s| ascii::lower(s)).collect();
        let mut out = Vec::new();
        for e in self.slide_entries(doc.root(), &prels) {
            if !made.contains(&ascii::lower(&edit::slide_name(&e.part))) {
                continue;
            }
            let Some(src) = self.ws.input_source(e.el) else {
                continue;
            };
            if let Some(id) = src.attr("id") {
                out.push(SlideCopy {
                    slide: edit::slide_name(&e.part),
                    source_id: id.into_owned(),
                });
            }
        }
        Ok(out)
    }
}
