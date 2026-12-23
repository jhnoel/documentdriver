use crate::*;
use ascii::lower;
use gostd::Result;
use pptx_derive::{PML, REL, is};
use pptx_model::{Deck, short_name};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// copySources maps the output address of every object the plan made as
/// a copy (object.duplicate, a group's copy, every object of a slide
/// slide.duplicate made) to the address in the input of the object it
/// was copied from, through copies of copies, and lists the objects it
/// made fresh.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CopySources {
    /// objects maps each object the plan created on a slide still in
    /// the deck to its source on the same slide, or to "" when it was
    /// made fresh (ops.Tx.ObjectCopies).
    pub(crate) objects: BTreeMap<String, String>,
    /// slides maps a copied slide (lower case) to the input slide it was
    /// copied from.
    pub(crate) slides: BTreeMap<String, String>,
}

impl CopySources {
    /// created returns the output address of every object the plan created
    /// on a slide still in the deck, fresh or as a copy (the keys of
    /// objects): plan.MarkNew marks every hazard on them new. Objects of a
    /// slide the plan made whole need no entry: the input has no hazards
    /// there to match.
    pub(crate) fn created(&self) -> BTreeMap<String, bool> {
        self.objects
            .keys()
            .map(|addr| (addr.clone(), true))
            .collect()
    }
}

/// copiesOf reads the plan's copies from tx: the objects it made as
/// copies on each of slides (the slides that are still in the deck) and
/// the slides slide.duplicate made, each resolved to its source in the
/// input deck in.
pub(crate) fn copies_of(
    in_: &DeckFile,
    tx: &pptx_ops::Tx,
    slides: &[String],
) -> Result<CopySources> {
    let mut c = CopySources::default();
    for s in slides {
        c.objects.extend(tx.object_copies(s)?);
    }
    let sc = tx.slide_copies()?;
    if sc.is_empty() {
        return Ok(c);
    }
    let (p, d) = in_.open_read()?;
    let rels = p.0.rels(&d.pres_part)?;
    let by_id = input_slide_ids(&d, &rels);
    for s in sc {
        if let Some(part) = by_id.get(&s.source_id) {
            c.slides.insert(lower(&s.slide), short_name(part));
        }
    }
    Ok(c)
}

/// inputSlideIDs maps each p:sldId@id of deck d's slide list to the
/// slide part its entry names through rels, the presentation part's
/// relationships. An id more than one entry holds, or whose entry names
/// no part, is left out: its slide cannot be derived.
pub(crate) fn input_slide_ids(d: &Deck, rels: &opc::Rels) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut dup = BTreeSet::new();
    let root = d.pres.root();
    let Some(lst) = pptx_derive::child(root, PML, "sldIdLst") else {
        return out;
    };
    for e in lst.elements_seq() {
        let Some(id) = e.attr("id").filter(|_| is(e, PML, "sldId")) else {
            continue;
        };
        let id = id.into_owned();
        if out.contains_key(&id) || dup.contains(&id) {
            out.remove(&id);
            dup.insert(id);
            continue;
        }
        let Some(rid) = pptx_derive::attr_ns(e, REL, "id") else {
            continue;
        };
        let Some(r) = rels.get(&rid).filter(|r| !r.external()) else {
            continue;
        };
        if let Ok(part) = rels.target_part(&r) {
            out.insert(id, part);
        }
    }
    out
}

impl CopySources {
    /// source returns the input address of the object at output address
    /// addr (slide3/s1001) when the plan made it as a copy, and false when
    /// it did not or the source cannot be derived. It follows copies of
    /// copies across both kinds: an object copied on a slide, then that
    /// slide copied, then the copy's object copied again. Each step moves to
    /// an object that existed before the copy was made, so the chain ends;
    /// the bound only guards a map that would say otherwise.
    pub(crate) fn source(&self, addr: &str) -> Option<String> {
        let mut addr = addr.to_string();
        let mut copied = false;
        for _ in 0..self.objects.len() + self.slides.len() + 1 {
            if let Some(src) = self.objects.get(&addr) {
                if src.is_empty() {
                    return None; // made fresh, or its source is gone
                }
                addr = src.clone();
                copied = true;
                continue;
            }
            let (slide, id) = addr.split_once('/')?;
            let Some(from) = self.slides.get(&lower(slide)) else {
                return copied.then_some(addr);
            };
            addr = format!("{from}/{id}");
            copied = true;
        }
        None
    }
}

/// nameSources ends the detail of each new hazard on a copy whose source
/// has the same kind in the input deck in with the source's address
/// (ruling C21): "; copied from slide1/s61, which has it in the input".
/// The input's hazards are the read model's and changed_hazards, read
/// once per source slide; a source on a slide the input does not have
/// (one slide.add made) has none.
pub(crate) fn name_sources(in_: &DeckFile, c: &CopySources, hz: &mut [Hazard]) -> Result<()> {
    if c.objects.is_empty() && c.slides.is_empty() {
        return Ok(());
    }
    let mut deck: Option<(Opened, Rc<Deck>)> = None;
    // by lower-case slide: kind and address
    let mut had: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for h in hz.iter_mut().filter(|h| h.new) {
        let Some(src) = c.source(&h.at) else { continue };
        let slide = src.split_once('/').map_or(&*src, |(slide, _)| slide);
        let key = lower(slide);
        if !had.contains_key(&key) {
            if deck.is_none() {
                deck = Some(in_.open_read()?);
            }
            if let Some((_, d)) = &deck {
                had.insert(key.clone(), slide_hazards(d, slide)?);
            }
        }
        if had
            .get(&key)
            .is_some_and(|set| set.contains(&format!("{} {src}", h.kind)))
        {
            h.detail += &format!("; copied from {src}, which has it in the input");
        }
    }
    Ok(())
}

/// slideHazards returns the set of kind and address of every hazard
/// slide has in deck d as result reports them: the read model's, and
/// those of changed_hazards on each object. A slide d does not have has none.
pub(crate) fn slide_hazards(d: &Deck, slide: &str) -> Result<BTreeSet<String>> {
    let Ok(part) = d.resolve_slide(slide) else {
        return Ok(BTreeSet::new()); // a slide the plan added: no hazards in the input
    };
    let s = d.read_slide(&part)?;
    let objects = s.objects.borrow().clone();
    let changed = objects.iter().flat_map(|o| changed_hazards(&s, o));
    Ok(hazards(&s)
        .into_iter()
        .chain(changed)
        .map(|x| format!("{} {}", x.kind, x.at))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_follow_copies_of_copies() {
        let map = |kv: &[(&str, &str)]| {
            kv.iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        };
        let c = CopySources {
            objects: map(&[
                ("slide1/s9", "slide1/s4"),
                ("slide5/s12", "slide5/s9"),
                ("slide1/s10", ""),
            ]),
            slides: map(&[("slide5", "slide1")]),
        };
        assert_eq!(c.source("slide5/s12").as_deref(), Some("slide1/s4"));
        assert_eq!(c.source("Slide5/s3").as_deref(), Some("slide1/s3"));
        for none in ["slide1/s4", "slide1/s10", "slide5/s10", "slide5"] {
            assert_eq!(c.source(none), None, "{none}");
        }
        assert_eq!(c.created().len(), 3);
    }
}
