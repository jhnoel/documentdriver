use crate::*;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashMap, HashSet};

impl Workspace {
    /// InputSource returns the element of the input that element n was
    /// copied from, following copies of copies through the edit core's
    /// provenance (core.Workspace.SourceOf), or nil when n is not a copy or
    /// its chain ends at an element the plan created fresh. The walk stops at
    /// a repeated element, so a cycle (never recorded by the core) gives nil.
    pub fn input_source(&self, n: Node) -> Option<Node> {
        let mut seen = HashSet::from([n]);
        let mut s = self.core.source_of(n);
        while let Some(e) = s {
            if seen.contains(&e) {
                break;
            }
            if !self.core.created(e) {
                return Some(e);
            }
            seen.insert(e);
            s = self.core.source_of(e);
        }
        None
    }

    /// CreatedObjects returns every object on slide part that the plan
    /// created and that is still on the slide, mapped to the object of the
    /// slide it was copied from (InputSource): a copy object.duplicate made,
    /// and each object inside a copied group. An object the plan made fresh
    /// (object.add, group.create), or a copy whose source is no longer on
    /// the slide (a later operation deleted it, so its address cannot be
    /// derived from the tree), maps to the zero Ref. An object of the input
    /// that group.create moved into a group the plan made is not listed: it
    /// is the input's (core.Workspace.Made).
    pub fn created_objects(
        &self,
        part: &str,
    ) -> std::result::Result<BTreeMap<Ref, Ref>, gostd::Error> {
        let (_, st) = self.sp_tree(part)?;
        let mut refs: HashMap<Node, Ref> = HashMap::new();
        let mut seen: HashMap<String, i64> = HashMap::new();
        let mut made: Vec<Node> = Vec::new();
        walk_projected(st, &mut |e| {
            let id = object_id(e);
            let n = seen.entry(id.clone()).or_insert(0);
            *n += 1;
            refs.insert(
                e,
                Ref {
                    part: part.to_string(),
                    id,
                    ord: *n,
                },
            );
            if self.core.made(e) {
                made.push(e);
            }
            true
        });
        let mut out = BTreeMap::new();
        for e in made {
            // the zero Ref when absent
            let from = self
                .input_source(e)
                .and_then(|s| refs.get(&s))
                .cloned()
                .unwrap_or_default();
            out.insert(refs[&e].clone(), from);
        }
        Ok(out)
    }
}
