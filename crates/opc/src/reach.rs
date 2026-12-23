use crate::*;
use std::collections::{BTreeMap, VecDeque};

/// What reach shows a relationship to: the part that has it, the
/// relationship, and the part it names.
pub type Visit<'a> = &'a mut dyn FnMut(&str, &Relationship, &str);

impl Package {
    /// Reach walks the package's internal relationships breadth first from
    /// source (a part name, or "/" for the package's own relationships) and
    /// returns every part it reaches, by PartKey: source itself when it is a
    /// part, and only parts the package has. A part for which skip returns
    /// true (skip may be nil) is neither returned nor walked from. visit, when
    /// not nil, sees every internal relationship to a part the package has,
    /// with the part whose relationships hold it, once per relationship,
    /// skipped targets included. complete is false when some relationships
    /// part on the way could not be read: what it names is unknown, so a
    /// caller proving that nothing else reaches a part must not rely on the
    /// walk.
    pub fn reach(
        &self,
        source: &str,
        mut skip: Option<&mut dyn FnMut(&str) -> bool>,
        mut visit: Option<Visit>,
    ) -> (BTreeMap<String, String>, bool) {
        let mut parts = BTreeMap::new();
        let mut complete = true;
        if source != "/" {
            if !self.has(source) {
                return (parts, true);
            }
            parts.insert(part_key(source), source.to_string());
        }
        let mut queue = VecDeque::from([source.to_string()]);
        while let Some(src) = queue.pop_front() {
            let Ok(rels) = self.rels(&src) else {
                complete = false;
                continue;
            };
            for r in rels.all() {
                if r.external() {
                    continue;
                }
                let Some(target) = rels.target_part(&r).ok().filter(|t| self.has(t)) else {
                    continue;
                };
                if let Some(visit) = &mut visit {
                    visit(&src, &r, &target);
                }
                let k = part_key(&target);
                if parts.contains_key(&k) || skip.as_mut().is_some_and(|skip| skip(&target)) {
                    continue;
                }
                parts.insert(k, target.clone());
                queue.push_back(target);
            }
        }
        (parts, complete)
    }

    /// OnlyFrom returns the parts that starts reach through internal
    /// relationships, starts included, and that nothing else refers to: not
    /// the package's relationships, nor any part outside the result, reached
    /// from the package or not. The names are sorted. It returns none when a
    /// relationships part outside them cannot be read, since what that names
    /// is unknown.
    pub fn only_from(&self, starts: &[String]) -> Vec<String> {
        let mut owned: BTreeMap<String, String> = BTreeMap::new();
        for s in starts {
            if !owned.contains_key(&part_key(s)) {
                let mut skip = |n: &str| owned.contains_key(&part_key(n));
                let (parts, _) = self.reach(s, Some(&mut skip), None);
                owned.extend(parts);
            }
        }
        let outside = self
            .names()
            .into_iter()
            .filter(|n| !owned.contains_key(&part_key(n)) && self.has(&rels_name(n)));
        let mut kept: BTreeMap<String, String> = BTreeMap::new();
        for source in std::iter::once("/".to_string()).chain(outside) {
            if kept.contains_key(&part_key(&source)) {
                continue;
            }
            let mut skip = |n: &str| kept.contains_key(&part_key(n));
            let (parts, complete) = self.reach(&source, Some(&mut skip), None);
            if !complete {
                return Vec::new();
            }
            kept.extend(parts);
        }
        owned.retain(|k, _| !kept.contains_key(k));
        owned.into_values().collect()
    }
}
