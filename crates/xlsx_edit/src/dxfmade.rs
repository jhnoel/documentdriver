use crate::*;
use gostd::Result;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// dxfsInput is the dxfs list as the plan found it, recorded before the
/// plan's first dxf append.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct DxfsInput {
    /// recorded is set once the rest is.
    pub(crate) recorded: bool,
    /// entries is the number of its entries (sml.Entries); a dxfId at or
    /// above it names an entry this plan appended.
    pub(crate) entries: usize,
    /// xml is the dxfs element's bytes as stored, None when the styles
    /// part had none.
    pub(crate) xml: Option<String>,
}

impl Styles {
    /// recordDxfs records the dxfs list as it is now in dxfsIn, once: WithDxf
    /// calls it before its first append, when the list still holds the
    /// input's entries only. h is the open part.
    pub(crate) fn record_dxfs(&self, h: &ooxml_edit::Handle) {
        if self.dxfs_in.borrow().recorded {
            return;
        }
        let xml = xlsx_sml::main_child(h.elem(0), "dxfs")
            .map(|c| String::from_utf8_lossy(&c.bytes()).into_owned());
        let entries = self.table().dxfs.len();
        *self.dxfs_in.borrow_mut() = DxfsInput {
            recorded: true,
            entries,
            xml,
        };
    }
}

impl Workspace {
    /// dropMadeDxfs removes the trailing dxfs entries this plan appended
    /// that nothing names at the end of the plan (dxfNamed), restoring the
    /// list as the input had it when all of them go, and the styles part
    /// itself when the plan added it and it is DefaultStyles again. It does
    /// nothing when the plan appended no dxf. Finish calls it before the
    /// sheets are flushed, while their overlays hold what the plan wrote.
    pub(crate) fn drop_made_dxfs(&self) -> Result<()> {
        let styles = self.styles.borrow().clone();
        let Some(st) = styles else {
            return Ok(());
        };
        let handle = st.h.borrow().clone();
        let Some(h) = handle else {
            return Ok(());
        };
        let input = st.dxfs_in.borrow().clone();
        let len = st.table().dxfs.len();
        if !input.recorded || len <= input.entries {
            return Ok(());
        }
        let named = self.dxf_named(&st, input.entries as i64)?;
        let mut keep = len;
        while keep > input.entries && !named.contains(&(keep as i64 - 1)) {
            keep -= 1;
        }
        if keep == len {
            return Ok(());
        }
        let root = h.elem(0);
        let Some(c) = xlsx_sml::main_child(root, "dxfs") else {
            return Ok(());
        };
        let (entries, _) = xlsx_sml::entries(c, "dxf");
        if entries.len() != len {
            // Not the list the plan appended to: leave it.
            return Ok(());
        }
        for &e in &entries[keep..] {
            h.remove_node(e)?;
        }
        Rc::make_mut(&mut *st.table.borrow_mut())
            .dxfs
            .truncate(keep);
        if keep > input.entries {
            // Some made entries stay: the count is the true number (C5).
            return h.set_attr(
                &ooxml_edit::Path(vec![sml().name("dxfs")]),
                "count",
                &keep.to_string(),
            );
        }
        match input.xml {
            None => h.remove_node(c)?,
            // The input's own element, bytes and all (its count as stored,
            // an empty one self-closed), parsed where it was.
            Some(xml) => match self.core.parse(root, xml.as_bytes(), &Default::default())?[..] {
                [n] => h.replace_with(c, n)?,
                _ => gostd::bail!("edit: the input's dxfs did not parse as one element"),
            },
        }
        self.drop_added_styles()
    }

    /// dropAddedStyles deletes the styles part this plan added
    /// (addStylesPart), its workbook relationship and its content type
    /// override, when the part holds DefaultStyles again: nothing the plan
    /// appended to it is left.
    pub(crate) fn drop_added_styles(&self) -> Result<()> {
        let styles = self.styles.borrow().clone();
        let Some(st) = styles.filter(|st| st.added.get()) else {
            return Ok(());
        };
        let part = st.part.borrow().clone();
        if self.pkg.part(&part)?.bytes()? != default_styles(&st.ns).as_bytes() {
            return Ok(());
        }
        let rels = self.pkg.rels(&self.wb)?;
        let key = opc::part_key(&part);
        for r in rels.all() {
            if rels
                .target_part(&r)
                .is_ok_and(|p| !r.external() && opc::part_key(&p) == key)
            {
                rels.remove(&r.id);
            }
        }
        self.delete_part(&part)?;
        *self.styles.borrow_mut() = None;
        Ok(())
    }

    /// dxfNamed returns the dxfIds of at least from that the plan's writes
    /// name: an attribute named dxfId, or ending in DxfId (a table's
    /// headerRowDxfId), in a tag the plan wrote. The texts looked at are the
    /// elements an open sheet's overlay holds (and the whole text of an
    /// open sheet the plan added or rewrote), and every part other than the
    /// styles part that the plan added or changed. A tag naming an id is the
    /// plan's unless the input held the same tag, byte for byte, in the same
    /// place (the element the overlay replaced, or the part's original): an
    /// entry at or above from did not exist in the input, so an input
    /// reference to one was dangling, and a rule the plan kept as it was
    /// does not keep a made entry alive. A text that cannot be lexed names
    /// every id. st is the plan's styles part.
    pub(crate) fn dxf_named(&self, st: &Styles, from: i64) -> Result<BTreeSet<i64>> {
        let mut named = BTreeSet::new();
        let all = || (from..st.table().dxfs.len() as i64).collect();
        let part = st.part.borrow().clone();
        let mut done = HashSet::from([opc::part_key(&part)]);
        let open: Vec<(String, Rc<Sheet>)> = self
            .open
            .borrow()
            .iter()
            .map(|(k, s)| (k.clone(), s.clone()))
            .collect();
        for (k, s) in open {
            done.insert(k);
            // The texts that may name an entry: one without "xfId" names none.
            let (mut input, mut cur) = (Vec::new(), Vec::new());
            if s.added || s.gen_.get() > 0 {
                if !s.added {
                    input.extend(
                        s.part
                            .original_rc()?
                            .filter(|x| x.contains("xfId"))
                            .map(|x| x.to_string()),
                    );
                }
                if s.base.borrow().contains("xfId") {
                    cur.push(s.base.borrow().to_string());
                }
            } else {
                let edited: Vec<String> = s.elems.borrow().keys().cloned().collect();
                let was = edited.iter().filter_map(|local| s.base_element(local));
                input.extend(was.filter(|x| x.contains("xfId")).map(|x| x.to_string()));
            }
            cur.extend(
                s.elems
                    .borrow()
                    .values()
                    .filter(|x| x.contains("xfId"))
                    .map(|x| x.to_string()),
            );
            if !diff_dxf_tags(&input, &cur, from, &mut named) {
                return Ok(all());
            }
        }
        for k in self.core.declared().parts() {
            if done.contains(&k) || !self.pkg.has(&k) {
                continue;
            }
            let pt = self.pkg.part(&k)?;
            if !pt.modified()? {
                continue;
            }
            let b = pt.bytes()?;
            let orig = pt.original_rc()?.unwrap_or_default();
            if !diff_dxf_tags(
                &[&*orig],
                &[&*String::from_utf8_lossy(&b)],
                from,
                &mut named,
            ) {
                return Ok(all());
            }
        }
        Ok(named)
    }
}

/// diff_dxf_tags marks in named the ids of the tags of cur not matched by
/// an equal tag of input (a multiset), and reports false when one cannot
/// be lexed.
fn diff_dxf_tags(
    input: &[impl AsRef<str>],
    cur: &[impl AsRef<str>],
    from: i64,
    named: &mut BTreeSet<i64>,
) -> bool {
    let mut held: HashMap<String, usize> = HashMap::new();
    let lexed = input.iter().all(|x| {
        scan_dxf_tags(x.as_ref(), from, &mut |tag, _| {
            *held.entry(tag.to_string()).or_default() += 1
        })
    });
    lexed
        && cur.iter().all(|x| {
            scan_dxf_tags(x.as_ref(), from, &mut |tag, ids| match held.get_mut(tag) {
                Some(n) if *n > 0 => *n -= 1,
                _ => named.extend(ids),
            })
        })
}

/// scanDxfTags calls fn with each tag of src (a part or a run of whole
/// elements) that has an attribute named dxfId or ending in DxfId whose
/// value is an index of at least from, and those indexes, in document
/// order; it reports false when src cannot be lexed.
pub(crate) fn scan_dxf_tags(src: &str, from: i64, fn_: &mut dyn FnMut(&str, &[i64])) -> bool {
    if !src.contains("xfId") {
        return true;
    }
    let mut ids = Vec::new();
    let mut i = 0;
    while i < src.len() as i64 {
        let Ok(t) = ooxml_xmlscan::next(src, i) else {
            return false;
        };
        i = t.end;
        ids.clear();
        for a in ooxml_xmlscan::attrs(src, t) {
            let name = a.name(src);
            let name = name.split_once(':').map_or(name, |(_, local)| local);
            if name != "dxfId" && !name.ends_with("DxfId") {
                continue;
            }
            ids.extend(xlsx_sml::parse_index(&a.value(src)).filter(|&id| id >= from));
        }
        if !ids.is_empty() {
            fn_(&src[t.start as usize..t.end as usize], &ids);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_the_input_held_names_nothing() {
        let rule = |id: i64| format!(r#"<cfRule dxfId="{id}"/>"#);
        let mut named = BTreeSet::new();
        // Rule 5 was there twice and is now three times; 7 is new; 1 is
        // below from.
        let input = [rule(5), rule(5)];
        let cur = [rule(5) + &rule(5) + &rule(5), rule(7) + &rule(1)];
        assert!(diff_dxf_tags(&input, &cur, 2, &mut named));
        assert_eq!(named, BTreeSet::from([5, 7]));
        assert!(!diff_dxf_tags(
            &[""],
            &[r#"<cfRule dxfId="3"#],
            2,
            &mut named
        ));
    }

    #[test]
    fn scans_attributes_ending_in_dxf_id() {
        let mut got = Vec::new();
        let src =
            r#"<t headerRowDxfId="4" x:dxfId="3" cellXfId="9" dataDxfId="x"><c dxfId="2"/></t>"#;
        assert!(scan_dxf_tags(src, 3, &mut |tag, ids| got.push((tag.len(), ids.to_vec()))));
        assert_eq!(got, [(src.find("<c").unwrap(), vec![4, 3])]);
    }
}
