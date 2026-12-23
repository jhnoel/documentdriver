use crate::*;
use gostd::errorf;
use ooxml_tree::{Kind, Node};
use pptx_derive::{P14, PML, REL, is};
use pptx_ops_edit::slide_name;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// SlideDelete is slide.delete: remove the slide from the slide list
/// (p:sldIdLst), the custom shows (p:custShowLst) and the sections
/// (p14:sectionLst), remove the presentation's relationships to it, and
/// delete the slide part with every part only it reaches (its notes
/// slide, comments, tags, charts, embeddings and media no other part
/// uses), each with its relationships part. Parts the rest of the deck
/// reaches (layouts, masters, the notes master, comment authors, shared
/// media) stay. It refuses the only slide, a slide another part links to
/// (a hyperlink or action on another slide, a zoom), and a slide the
/// presentation part names from anything but its slide list and custom
/// shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideDelete {
    pub slide: String,
}

/// SlideReorder is slide.reorder: move the slide immediately before or
/// after another slide in the slide list. When the deck has sections the
/// slide also moves into the other slide's section, beside it; a section
/// left empty stays. A move that leaves the slide order as it was
/// changes nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideReorder {
    pub slide: String,
    pub to: String,
    /// Position is "before" or "after".
    pub position: String,
}

/// refuse returns the operation_failed error of a slide operation at
/// field, which the edit result reports at that field of the operation.
pub(crate) fn refuse(field: &str, hint: &str, msg: impl Into<String>) -> gostd::Error {
    cli::Error::new(cli::CODE_OPERATION_FAILED, field, msg)
        .with_hint(hint)
        .into()
}

/// slide_unreadable is the unreadable_target error of a slide operation
/// at field, reporting cause with detail.
pub(crate) fn slide_unreadable(
    field: &str,
    msg: &str,
    detail: String,
    cause: gostd::Error,
) -> gostd::Error {
    cli::Error {
        detail,
        cause: Some(cause),
        ..cli::Error::new(cli::CODE_UNREADABLE_TARGET, field, msg)
    }
    .into()
}

impl Tx {
    /// slideAt resolves a slide address of field: not_found at the field
    /// when the deck's slide list has no such slide (or an earlier operation
    /// deleted it).
    pub(crate) fn slide_at(&self, field: &str, slide: &str) -> gostd::Result<String> {
        self.slide_part(slide).map_err(|err| {
            if !err.is(&pptx_ops_edit::err_bad_address()) {
                return err;
            }
            let text = err.to_string();
            let mut e = cli::Error::new(
                cli::CODE_NOT_FOUND,
                field,
                text.strip_prefix("edit: ").unwrap_or(&text),
            );
            e.hint = format!(
                "slides are as `{}` lists them, such as slide3",
                cli::spell("pptx", "read")
            );
            e.cause = Some(err);
            e.into()
        })
    }
}

/// sldEntry is one p:sldId of the slide list whose relationship resolves
/// to a slide part of the package.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct SldEntry {
    pub(crate) el: Node,
    pub(crate) part: String,
    /// p:sldId@id, which sections refer to
    pub(crate) id: String,
}

impl Tx {
    /// slideEntries returns the p:sldId elements of the presentation root's
    /// p:sldIdLst whose relationship resolves to a part the package has, in
    /// order, with the part each names.
    pub(crate) fn slide_entries(
        &self,
        root: impl Into<Option<Node>>,
        prels: &opc::Rels,
    ) -> Vec<SldEntry> {
        let mut out = Vec::new();
        let Some(lst) = pptx_derive::child(root, PML, "sldIdLst") else {
            return out;
        };
        for e in lst.elements_seq() {
            if !is(e, PML, "sldId") {
                continue;
            }
            let Some(rid) = pptx_derive::attr_ns(e, REL, "id") else {
                continue;
            };
            let Some(r) = prels.get(&rid).filter(|r| !r.external()) else {
                continue;
            };
            let Ok(part) = prels.target_part(&r) else {
                continue;
            };
            if !self.pkg.has(&part) {
                continue;
            }
            out.push(SldEntry {
                el: e,
                part,
                id: e.attr("id").unwrap_or_default().into_owned(),
            });
        }
        out
    }
}

/// entryOf returns the one slide list entry of part, or an
/// operation_failed at field when the list names the slide more than
/// once.
pub(crate) fn entry_of(entries: &[SldEntry], part: &str, field: &str) -> gostd::Result<SldEntry> {
    let key = opc::part_key(part);
    let found: Vec<&SldEntry> = entries
        .iter()
        .filter(|e| opc::part_key(&e.part) == key)
        .collect();
    match found[..] {
        [e] => Ok(e.clone()),
        [] => Err(errorf!("{part} is not in the slide list")),
        _ => Err(refuse(
            field,
            "",
            format!(
                "the slide list names {} {} times; the tool does not choose one",
                slide_name(part),
                found.len()
            ),
        )),
    }
}

/// sectionSlides returns the p14:sldId elements of the presentation's
/// sections (p14:sectionLst/p14:section/p14:sldIdLst) that name slide id,
/// and whether the presentation has sections at all.
pub(crate) fn section_slides(root: Node, id: &str) -> (Vec<Node>, bool) {
    let mut out = Vec::new();
    let mut has = false;
    root.walk(&mut |n| {
        if n.kind() != Kind::ElementNode {
            return false;
        }
        if is(n, P14, "sectionLst") {
            has = true;
        }
        if is(n, P14, "sldId") && is(n.parent(), P14, "sldIdLst") {
            if n.attr("id").unwrap_or_default() == id {
                out.push(n);
            }
            return false;
        }
        true
    });
    (out, has)
}

impl Op for SlideDelete {
    /// Name implements Op.
    fn name(&self) -> String {
        "slide.delete".into()
    }

    /// apply deletes the slide and what only it reaches.
    fn apply(&mut self, t: &Rc<Tx>) -> gostd::Result<()> {
        let part = t.slide_at("at", &self.slide)?;
        let name = slide_name(&part);
        if t.ws.slides()?.len() < 2 {
            return Err(refuse(
                "at",
                "add a slide before deleting this one",
                format!("{name} is the only slide; a presentation keeps at least one"),
            ));
        }
        if let Err(err) = t.pkg.rels(&part) {
            let detail = err.to_string();
            return Err(slide_unreadable(
                "at",
                "the slide's relationships cannot be read, so what only it holds cannot be found",
                detail,
                err,
            ));
        }
        let pres = t.ws.presentation()?;
        let prels = t.pkg.rels(&pres)?;
        let key = opc::part_key(&part);
        let (owned, in_) = t.held_by(&part, &pres)?;
        let (stale, folded) = t.unused_links(&name, &in_)?;
        let mut rids = BTreeSet::new();
        for r in prels.all() {
            if r.external() {
                continue;
            }
            if prels
                .target_part(&r)
                .is_ok_and(|tp| opc::part_key(&tp) == key)
            {
                rids.insert(r.id);
            }
        }
        let h = t.ws.presentation_region()?;
        let (mut gone, ids) =
            names_of(h.elem(0), &rids).map_err(|err| refuse("at", "", format!("{name}: {err}")))?;
        for id in &ids {
            gone.extend(section_slides(h.elem(0), id).0);
        }
        for e in gone {
            h.remove_node(e)?;
        }
        if !rids.is_empty() {
            t.ws.declare_part(&prels.name());
            for rid in &rids {
                prels.remove(rid);
            }
        }
        for (src, rids) in &folded {
            t.unfold(src, rids)?;
        }
        for l in &stale {
            let rels = t.pkg.rels(&l.src)?;
            t.ws.declare_part(&rels.name());
            rels.remove(&l.rid);
        }
        for p in &owned {
            let rp = opc::rels_name(p);
            if t.pkg.has(&rp) {
                t.drop_part(&rp)?;
            }
            t.drop_part(p)?;
        }
        t.ws.slides_changed();
        t.deleted_slides.borrow_mut().push(name);
        Ok(())
    }
}

/// relEdge is one internal relationship of the package: the keys of its
/// source ("/" for the package) and target parts, the source's name and
/// the relationship's id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RelEdge {
    pub(crate) src: String,
    pub(crate) target: String,
    pub(crate) name: String,
    pub(crate) rid: String,
}

impl Tx {
    /// heldBy returns the slide part and every part only it holds, sorted:
    /// the parts the slide reaches through internal relationships that no
    /// relationship from a part outside that set targets (the rule media
    /// release follows: a part goes only when nothing else in the package,
    /// reached or not, refers to it). It also returns the relationships to
    /// the slide from parts outside the set other than the presentation. A
    /// relationships part that cannot be read refuses the operation: what it
    /// refers to is unknown.
    pub(crate) fn held_by(
        &self,
        part: &str,
        pres: &str,
    ) -> gostd::Result<(Vec<String>, Vec<InLink>)> {
        let mut edges = Vec::new();
        for n in self.pkg.names() {
            let Some(src) = rels_source(&n) else { continue };
            let rels = self.pkg.rels(&src).map_err(|err| {
                refuse(
                    "at",
                    "",
                    format!(
                        "{n} cannot be read, so what refers to {} cannot be known: {err}",
                        slide_name(part)
                    ),
                )
            })?;
            for r in rels.all() {
                if r.external() {
                    continue;
                }
                if let Ok(tp) = rels.target_part(&r) {
                    edges.push(RelEdge {
                        src: opc::part_key(&src),
                        target: opc::part_key(&tp),
                        name: src.clone(),
                        rid: r.id,
                    });
                }
            }
        }
        let key = opc::part_key(part);
        let (mut owned, _) = self.pkg.reach(part, None, None);
        keep_owned(&mut owned, &edges, &key);
        let pres_key = opc::part_key(pres);
        let in_ = edges
            .into_iter()
            .filter(|e| e.target == key && !owned.contains_key(&e.src) && e.src != pres_key)
            .map(|e| InLink {
                src: e.name,
                rid: e.rid,
            })
            .collect();
        Ok((owned.into_values().collect(), in_))
    }
}

/// keepOwned removes from owned every part that a part outside it targets,
/// until none is left; key, the slide, always stays. Each edge is looked at
/// at most twice, however long the chain of parts.
fn keep_owned(owned: &mut BTreeMap<String, String>, edges: &[RelEdge], key: &str) {
    let mut from: BTreeMap<&str, Vec<&str>> = BTreeMap::new(); // the targets of each owned part
    let mut gone: Vec<&str> = Vec::new(); // parts targeted from outside owned
    for e in edges.iter().filter(|e| e.target != key) {
        if owned.contains_key(&e.src) {
            from.entry(&e.src).or_default().push(&e.target);
        } else {
            gone.push(&e.target);
        }
    }
    while let Some(t) = gone.pop() {
        if owned.remove(t).is_some() {
            gone.extend(from.remove(t).unwrap_or_default());
        }
    }
}

/// inLink is a relationship rid of part src to the slide being deleted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct InLink {
    pub(crate) src: String,
    pub(crate) rid: String,
}

impl Tx {
    /// unusedLinks returns the relationships to the slide that nothing in
    /// their part refers to any more (left by an object.delete of the shape
    /// whose action used it), which slide.delete removes with the slide. A
    /// relationship an attribute still uses is a link (a hyperlink or action
    /// that jumps to the slide, a zoom): it refuses the operation, as does a
    /// part that cannot be read to tell. One used only by the entry of a
    /// slide folded in outline view (folded_slide) is no link: it is among
    /// those returned, and its id is in the map under its part, so that the
    /// entry goes with it.
    pub(crate) fn unused_links(
        &self,
        name: &str,
        in_: &[InLink],
    ) -> gostd::Result<(Vec<InLink>, IdsByPart)> {
        let mut stale = Vec::new();
        let mut folded = IdsByPart::new();
        let mut links = Vec::new();
        // The relationship ids each source's attributes use, and those its
        // folded_slide entries do; None for a source that cannot be read.
        let mut used: BTreeMap<&str, Option<[BTreeSet<String>; 2]>> = BTreeMap::new();
        for l in in_ {
            let u = used.entry(&l.src).or_insert_with(|| {
                let doc = self.pkg.part(&l.src).and_then(|pt| pt.tree()).ok()?;
                let mut u = [BTreeSet::new(), BTreeSet::new()];
                if let Some(root) = doc.root() {
                    root.walk(&mut |n| {
                        u[usize::from(folded_slide(n))].extend(
                            n.attrs()
                                .into_iter()
                                .filter(|a| is_rel_attr(n, a))
                                .map(|a| a.value.into_owned()),
                        );
                        true
                    });
                }
                Some(u)
            });
            if let Some([links, folds]) = u
                && !links.contains(&l.rid)
            {
                stale.push(l.clone());
                if folds.contains(&l.rid) {
                    folded
                        .entry(l.src.clone())
                        .or_default()
                        .insert(l.rid.clone());
                }
                continue;
            }
            links.push(format!("{} (relationship {})", link_source(&l.src), l.rid));
        }
        if !links.is_empty() {
            return Err(refuse(
                "at",
                "remove the links and actions that jump to it first, or delete the objects that hold them",
                format!(
                    "{name} is the target of {}; deleting it would leave a link to a part that is gone",
                    links.join(", ")
                ),
            ));
        }
        Ok((stale, folded))
    }

    /// unfold removes from part src the folded_slide entries that name one
    /// of the relationships rids; the list stays, empty or not.
    fn unfold(&self, src: &str, rids: &BTreeSet<String>) -> gostd::Result<()> {
        let h = self.ws.part_region(src)?;
        let mut gone = Vec::new();
        h.elem(0).walk(&mut |n| {
            if n.kind() != Kind::ElementNode {
                return false;
            }
            let named =
                |a: &ooxml_tree::Attribute| rids.contains(a.value.as_ref()) && is_rel_attr(n, a);
            if folded_slide(n) && n.attrs().iter().any(named) {
                gone.push(n);
            }
            true
        });
        gone.into_iter().try_for_each(|n| h.remove_node(n))
    }
}

/// IdsByPart are relationship ids under the part they are of.
type IdsByPart = BTreeMap<String, BTreeSet<String>>;

/// folded_slide reports whether n is the entry of a slide folded to its
/// title in outline view (p:sld in the p:sldLst of p:outlineViewPr in the
/// view properties part): how the editor last showed the slide, not a link
/// to it.
fn folded_slide(n: Node) -> bool {
    let list = n.parent();
    is(n, PML, "sld")
        && is(list, PML, "sldLst")
        && is(list.and_then(Node::parent), PML, "outlineViewPr")
}

/// isRelAttr reports whether attribute a of element n is in the
/// relationships namespace (r:id, r:embed, r:link), whose value names a
/// relationship of the part.
pub(crate) fn is_rel_attr(n: Node, a: &ooxml_tree::Attribute) -> bool {
    match a.name.split_once(':') {
        None | Some(("xmlns", _)) => false,
        Some((_, local)) => pptx_derive::attr_ns(n, REL, local).is_some_and(|v| v == a.value),
    }
}

/// linkSource names the part a link comes from: a slide by its address,
/// anything else by its part name.
pub(crate) fn link_source(part: &str) -> String {
    if opc::part_key(part).starts_with("/ppt/slides/") {
        return slide_name(part);
    }
    part.into()
}

/// namesOf returns the elements of the presentation part that name the
/// slide through one of the relationship ids rids (its p:sldId entries
/// and the p:sld entries of custom shows), and the p:sldId@id of each
/// slide list entry. Any other element holding one of the ids is an
/// error: the tool does not know what removing the slide would do to it.
pub(crate) fn names_of(
    root: Node,
    rids: &BTreeSet<String>,
) -> gostd::Result<(Vec<Node>, BTreeSet<String>)> {
    let mut out = Vec::new();
    let mut ids = BTreeSet::new();
    let mut other = Vec::new();
    root.walk(&mut |n| {
        if n.kind() != Kind::ElementNode {
            return false;
        }
        for a in n.attrs() {
            if !rids.contains(a.value.as_ref()) || !is_rel_attr(n, &a) {
                continue;
            }
            let p = n.parent();
            if is(n, PML, "sldId") && is(p, PML, "sldIdLst") {
                out.push(n);
                if let Some(id) = n.attr("id") {
                    ids.insert(id.into_owned());
                }
            } else if is(n, PML, "sld")
                && is(p, PML, "sldLst")
                && is(p.and_then(Node::parent), PML, "custShow")
            {
                out.push(n);
            } else {
                other.push(n.name());
            }
        }
        true
    });
    if !other.is_empty() {
        gostd::bail!(
            "the presentation part also names it from {}, which the tool does not edit",
            other.join(", ")
        );
    }
    Ok((out, ids))
}

impl Op for SlideReorder {
    /// Name implements Op.
    fn name(&self) -> String {
        "slide.reorder".into()
    }

    /// apply moves the slide beside the other one, in the slide list and,
    /// when the deck has sections, into the other slide's section.
    fn apply(&mut self, t: &Rc<Tx>) -> gostd::Result<()> {
        let part = t.slide_at("at", &self.slide)?;
        let to = t.slide_at("to", &self.to)?;
        if opc::part_key(&part) == opc::part_key(&to) {
            return Err(refuse(
                "to",
                "",
                "a slide cannot be placed relative to itself",
            ));
        }
        let slides = t.ws.slides()?;
        let order = moved(&slides, &part, &to, &self.position);
        if order == slides {
            return Ok(());
        }
        let pres = t.ws.presentation()?;
        let prels = t.pkg.rels(&pres)?;
        let h = t.ws.presentation_region()?;
        let root = h.elem(0);
        let entries = t.slide_entries(root, &prels);
        let x = entry_of(&entries, &part, "at")?;
        let y = entry_of(&entries, &to, "to")?;
        reslot(&h, x.el, y.el, &self.position)?;
        let (xs, has) = section_slides(root, &x.id);
        if has {
            let (ys, _) = section_slides(root, &y.id);
            for (field, slide, n) in [("at", &part, xs.len()), ("to", &to, ys.len())] {
                if n != 1 {
                    return Err(refuse(
                        field,
                        "",
                        format!(
                            "the sections (p14:sectionLst) list {} {n} times, not once; the tool does not choose its section",
                            slide_name(slide)
                        ),
                    ));
                }
            }
            reslot(&h, xs[0], ys[0], &self.position)?;
        }
        t.ws.slides_changed();
        // Every slide whose index the move changes: the moved one and those
        // between its old and new place.
        let changed = order
            .iter()
            .zip(&slides)
            .filter(|(s, was)| opc::part_key(s) != opc::part_key(was));
        t.moved_slides
            .borrow_mut()
            .extend(changed.map(|(s, _)| slide_name(s)));
        Ok(())
    }
}

/// reslot moves n immediately before or after ref. When both are entries
/// of one list, the whitespace between the entries stays where it is:
/// each entry whose place changes is replaced, in its place, by a copy
/// of the one that goes there (an entry is one empty element, p:sldId or
/// p14:sldId, so the copy is its bytes), and moves that end where they
/// started leave the list's bytes as they were. Entries of two lists (a
/// slide joining another section) move as put moves them. An entry placed
/// beside itself stays where it is.
pub(crate) fn reslot(
    h: &ooxml_edit::Handle,
    n: Node,
    ref_: Node,
    position: &str,
) -> gostd::Result<()> {
    if n == ref_ {
        return Ok(());
    }
    let Some(list) = n.parent().filter(|l| Some(*l) == ref_.parent()) else {
        return put(h, n, ref_, position);
    };
    let cur: Vec<Node> = list.elements_seq().collect();
    let mut want = Vec::with_capacity(cur.len());
    for &e in &cur {
        if e == n {
            continue;
        }
        if e != ref_ {
            want.push(e);
        } else if position == "before" {
            want.extend([n, e]);
        } else {
            want.extend([e, n]);
        }
    }
    // Copy every entry that changes place while all are in the list
    // (their namespaces in scope), then put each copy in its place.
    let mut cp = Vec::new();
    for (i, &e) in cur.iter().enumerate() {
        if want[i] != e {
            cp.push((e, h.workspace().copy(want[i])?));
        }
    }
    for (e, c) in cp {
        h.replace_with(e, c)?;
    }
    Ok(())
}

/// put moves n immediately before or after ref through the region h.
pub(crate) fn put(
    h: &ooxml_edit::Handle,
    n: Node,
    ref_: Node,
    position: &str,
) -> gostd::Result<()> {
    if position == "before" {
        return h.put_before(n, ref_);
    }
    h.put_after(n, ref_)
}

/// moved returns the slide order with part moved immediately before or
/// after to.
pub(crate) fn moved(slides: &[String], part: &str, to: &str, position: &str) -> Vec<String> {
    let mut out: Vec<String> = slides
        .iter()
        .filter(|s| opc::part_key(s) != opc::part_key(part))
        .cloned()
        .collect();
    match out
        .iter()
        .position(|s| opc::part_key(s) == opc::part_key(to))
    {
        Some(i) => {
            out.insert(if position == "after" { i + 1 } else { i }, part.into());
            out
        }
        None => slides.to_vec(),
    }
}

impl Tx {
    /// DeletedSlides returns the addresses (slide3) of the slides the plan
    /// deleted so far, in the order deleted.
    pub fn deleted_slides(&self) -> Vec<String> {
        self.deleted_slides.borrow().clone()
    }

    /// MovedSlides returns the addresses of the slides whose index a
    /// slide.reorder changed so far (the moved slide and those it passed),
    /// each once, in the order first changed.
    pub fn moved_slides(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in self.moved_slides.borrow().iter() {
            if !out.contains(s) {
                out.push(s.clone());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// edge is a relationship from part src to part target.
    fn edge(src: u64, target: u64) -> RelEdge {
        RelEdge {
            src: src.to_string(),
            target: target.to_string(),
            ..Default::default()
        }
    }

    /// rescan is keep_owned as a scan of every edge until nothing changes.
    fn rescan(owned: &mut BTreeMap<String, String>, edges: &[RelEdge], key: &str) {
        let mut changed = true;
        while changed {
            changed = false;
            for e in edges {
                if !owned.contains_key(&e.src) && e.target != key {
                    changed |= owned.remove(&e.target).is_some();
                }
            }
        }
    }

    #[test]
    fn keeps_what_only_the_slide_holds() {
        let mut x = 12345_u64;
        let mut r = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        for _ in 0..5000 {
            let n = 2 + r(9);
            let edges: Vec<_> = (0..r(16)).map(|_| edge(r(n), r(n))).collect();
            let mut got: BTreeMap<_, _> = (0..n)
                .filter(|&i| i == 0 || r(3) > 0)
                .map(|i| (i.to_string(), String::new()))
                .collect();
            let mut want = got.clone();
            keep_owned(&mut got, &edges, "0");
            rescan(&mut want, &edges, "0");
            assert_eq!(got, want, "{edges:?}");
        }
        // A long chain, each part held by the next, the last from outside.
        let n = 50_000;
        let mut owned = (0..n).map(|i| (i.to_string(), String::new())).collect();
        let edges: Vec<_> = (1..=n).map(|i| edge(i, i - 1)).collect();
        keep_owned(&mut owned, &edges, "0");
        assert_eq!(owned.into_keys().collect::<Vec<_>>(), ["0"]);
    }

    #[test]
    fn moved_places_the_slide_beside_the_other() {
        let s = |x: &str| x.split(' ').map(str::to_string).collect::<Vec<_>>();
        let slides = s("/a.xml /b.xml /c.xml");
        assert_eq!(
            moved(&slides, "/A.xml", "/c.xml", "after"),
            s("/b.xml /c.xml /A.xml")
        );
        assert_eq!(
            moved(&slides, "/c.xml", "/a.xml", "before"),
            s("/c.xml /a.xml /b.xml")
        );
        assert_eq!(moved(&slides, "/a.xml", "/z.xml", "before"), slides);
    }
}
