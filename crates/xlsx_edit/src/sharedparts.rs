use crate::*;

impl Sheet {
    /// part_shared reports whether a source other than the sheet (another
    /// sheet, usually) has an internal relationship to part: a change to it
    /// for this sheet changes what the other shows. The package's
    /// relationships are counted in one walk, on the first call; a part
    /// added since has the one relationship its sheet took. A relationships
    /// part that does not parse counts nothing.
    pub fn part_shared(&self, part: &str) -> gostd::Result<bool> {
        if self.w.part_refs.borrow().is_none() {
            let mut refs = std::collections::HashMap::<String, i64>::new();
            let mut count = |_: &opc::Relationship, target: &str| {
                *refs.entry(opc::part_key(target)).or_default() += 1;
            };
            self.w.reach("/", "", Some(&mut count));
            *self.w.part_refs.borrow_mut() = Some(refs);
        }
        let own = self.rels_to(part)?;
        let refs = self.w.part_refs.borrow();
        let all = refs.as_ref().and_then(|r| r.get(&opc::part_key(part)));
        Ok(all.is_some_and(|&n| n > own))
    }

    /// rels_to returns the number of the sheet's internal relationships
    /// that target part.
    pub fn rels_to(&self, part: &str) -> gostd::Result<i64> {
        let rels = self.w.pkg.rels(&self.part_name())?;
        let key = opc::part_key(part);
        let named = rels.all().into_iter().filter(|r| {
            !r.external()
                && rels
                    .target_part(r)
                    .is_ok_and(|target| opc::part_key(&target) == key)
        });
        Ok(named.count() as i64)
    }
}
