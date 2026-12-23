use crate::*;
use ooxml_tree::Document;
use pptx_derive::{PML, child};
use std::collections::HashSet;

/// LayoutInfo is one slide layout as the deck summary lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayoutInfo {
    /// Part is the layout's part name; its address is ShortName(Part)
    /// (slideLayout2).
    pub part: String,
    /// Name is p:cSld@name, when HasName.
    pub name: String,
    pub has_name: bool,
    /// Type is p:sldLayout@type, when HasType.
    pub type_: String,
    pub has_type: bool,
    /// Master is the part name of the master whose layout list names it.
    pub master: String,
    /// Placeholders are the placeholders a slide slide.add makes from the
    /// layout gets, in order (derive.NewSlidePlaceholders).
    pub placeholders: Vec<pptx_derive::PhRef>,
}

impl Deck {
    /// Layouts lists the deck's slide layouts: for each master of the
    /// presentation's p:sldMasterIdLst, in order, the layouts of its
    /// p:sldLayoutIdLst, in order, each once. A master or layout whose part
    /// is missing or cannot be read is left out, with an omission whose Prop
    /// is the part name (the relationship id when the part is not known).
    pub fn layouts(&self) -> (Vec<LayoutInfo>, Vec<Omission>) {
        let mut out = Vec::new();
        let mut om = Vec::new();
        let mut seen = HashSet::new();
        let unreadable =
            |err: &gostd::Error| format!("relationships cannot be read: {}", cli::explain(err));
        let prels = match self.pkg.rels(&self.pres_part) {
            Ok(r) => r,
            Err(err) => {
                return (
                    Vec::new(),
                    vec![Omission {
                        prop: self.pres_part.clone(),
                        reason: unreadable(&err).into(),
                    }],
                );
            }
        };
        for mid in pptx_derive::list_rids(root_of(self.pres), "sldMasterIdLst", "sldMasterId") {
            let (master, doc) = match self.target(&prels, &mid, ooxml_ctypes::REL_SLIDE_MASTER) {
                Ok(t) => t,
                Err((prop, err)) => {
                    om.push(Omission {
                        prop,
                        reason: cli::explain(&err).into(),
                    });
                    continue;
                }
            };
            let mrels = match self.pkg.rels(&master) {
                Ok(r) => r,
                Err(err) => {
                    om.push(Omission {
                        prop: master,
                        reason: unreadable(&err).into(),
                    });
                    continue;
                }
            };
            for lid in pptx_derive::list_rids(root_of(doc), "sldLayoutIdLst", "sldLayoutId") {
                let (layout, ldoc) = match self.target(&mrels, &lid, ooxml_ctypes::REL_SLIDE_LAYOUT)
                {
                    Ok(t) => t,
                    Err((prop, err)) => {
                        om.push(Omission {
                            prop,
                            reason: cli::explain(&err).into(),
                        });
                        continue;
                    }
                };
                if !seen.insert(opc::part_key(&layout)) {
                    continue;
                }
                let root = root_of(ldoc);
                let name = child(root, PML, "cSld").and_then(|c| c.attr("name"));
                let type_ = root.and_then(|r| r.attr("type"));
                out.push(LayoutInfo {
                    part: layout,
                    has_name: name.is_some(),
                    name: name.unwrap_or_default().into_owned(),
                    has_type: type_.is_some(),
                    type_: type_.unwrap_or_default().into_owned(),
                    master: master.clone(),
                    placeholders: pptx_derive::new_slide_placeholders(root)
                        .into_iter()
                        .map(|sp| pptx_derive::read_ph(sp).unwrap_or_default())
                        .collect(),
                });
            }
        }
        (out, om)
    }

    /// target resolves relationship id rid of rels, which must be an
    /// internal relationship of type want, to its part and parsed tree. The
    /// returned name, also that of an error, is the part name, or the id when the part is not known.
    pub(crate) fn target(
        &self,
        rels: &opc::Rels,
        rid: &str,
        want: &str,
    ) -> Result<(String, Document), (String, gostd::Error)> {
        let Some(r) = rels.get(rid) else {
            return Err((
                rid.to_string(),
                gostd::errorf!("relationship {rid} of {} is missing", rels.name()),
            ));
        };
        if r.external() || !rel_type(&r.type_, want) {
            let err = gostd::errorf!(
                "relationship {rid} of {} is not an internal {} relationship",
                rels.name(),
                ooxml_ctypes::last(want)
            );
            return Err((rid.to_string(), err));
        }
        let name = rels.target_part(&r).map_err(|err| (rid.to_string(), err))?;
        if !self.pkg.has(&name) {
            return Err((name, gostd::errors::new("the part is missing")));
        }
        let pt = match self.pkg.part(&name) {
            Ok(pt) => pt,
            Err(err) => return Err((name, err)),
        };
        match pt.tree() {
            Ok(doc) => Ok((name, doc)),
            Err(err) => Err((
                name,
                gostd::errorf!("the part cannot be read: {}", cli::explain(&err)),
            )),
        }
    }
}
