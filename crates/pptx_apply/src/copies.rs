use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
    pub(crate) objects: std::collections::BTreeMap<String, String>,
    /// slides maps a copied slide (lower case) to the input slide it was
    /// copied from.
    pub(crate) slides: std::collections::BTreeMap<String, String>,
}

impl CopySources {
    /// created returns the output address of every object the plan created
    /// on a slide still in the deck, fresh or as a copy (the keys of
    /// objects): plan.MarkNew marks every hazard on them new. Objects of a
    /// slide the plan made whole need no entry: the input has no hazards
    /// there to match.
    pub(crate) fn created(&self) -> std::collections::BTreeMap<String, bool> {
        todo!()
    }
}

/// copiesOf reads the plan's copies from tx: the objects it made as
/// copies on each of slides (the slides that are still in the deck) and
/// the slides slide.duplicate made, each resolved to its source in the
/// input deck in.
pub(crate) fn copies_of(in_: &str, tx: &pptx_ops::Tx, slides: &[String]) -> std::result::Result<CopySources, gostd::Error> {
    todo!()
}

/// inputSlideIDs maps each p:sldId@id of deck d's slide list to the
/// slide part its entry names through rels, the presentation part's
/// relationships. An id more than one entry holds, or whose entry names
/// no part, is left out: its slide cannot be derived.
pub(crate) fn input_slide_ids(d: &pptx_model::Deck, rels: &opc::Rels) -> std::collections::BTreeMap<String, String> {
    todo!()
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
        todo!()
    }
}

/// nameSources ends the detail of each new hazard on a copy whose source
/// has the same kind in the input deck in with the source's address
/// (ruling C21): "; copied from slide1/s61, which has it in the input".
/// The input's hazards are the read model's and inset-overflow, read
/// once per source slide; a source on a slide the input does not have
/// (one slide.add made) has none.
pub(crate) fn name_sources(in_: &str, c: &CopySources, hz: &[plan::Hazard]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// slideHazards returns the set of kind and address of every hazard
/// slide has in deck d as result reports them: the read model's, and
/// inset-overflow on each object. A slide d does not have has none.
pub(crate) fn slide_hazards(d: &Rc<pptx_model::Deck>, slide: &str) -> std::result::Result<std::collections::BTreeMap<String, bool>, gostd::Error> {
    todo!()
}
