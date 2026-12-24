use crate::*;
use docx_revise::err_settle;
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// renderSettled renders the final or original view as accept-all or
/// reject-all actually leaves the document (surface.rs render_settled): a
/// private copy of the main document and of its headers and footers is
/// settled and rendered. Its paragraphs carry the source's addresses and
/// story positions, and the returned regions and blocks name the source's
/// paragraphs. It reports false when the copy cannot be settled; the caller
/// then renders the view from the unsettled document.
pub(crate) fn render_settled(
    d: &Rc<docx_model::Document>,
    v: View,
    opt: &Options,
    agent: bool,
) -> std::result::Result<Option<Rendered>, gostd::Error> {
    let Some(SettledMain { cp, orig, .. }) = settle_main(d, v)? else {
        return Ok(None);
    };
    let mut overlay = BTreeMap::new();
    // The addresses of the other stories, those of a copy by the copy's nodes.
    let mut story: HashMap<Node, docx_model::ParaID> = story_paragraphs(d)
        .into_iter()
        .map(|p| (p.node, docx_model::ParaID { id: p.id, ord: -1 }))
        .collect();
    for part in chrome_part_names(&d.pkg, &cp) {
        let Some(px) = d.pkg.parse_part(&part) else {
            continue;
        };
        let originals = d.pkg.part(&part).map(|x| x.all_paragraphs());
        let Some(settled) = settle_paired(&px, &originals.unwrap_or_default(), v)? else {
            return Ok(None);
        };
        let moved = settled.orig.iter();
        let moved = moved.filter_map(|(&c, o)| Some((c, story.get(o)?.clone())));
        let moved: Vec<_> = moved.collect();
        story.extend(moved);
        overlay.insert(part, px);
    }
    let source = d.para_ids();
    let address = |c: Node| Some((c, source.ids.get(orig.get(&c)?)?.clone()));
    let ids: ParaIDs = Rc::new(
        cp.all_paragraphs()
            .into_iter()
            .filter_map(address)
            .collect(),
    );
    let r = new_renderer(d, &cp, v, opt, Rc::new(overlay), agent);
    r.story.replace(Some(Rc::new(story)));
    let mut out = r.render_parts(&ids, None);
    if let Some(err) = r.err.take() {
        return Err(err);
    }
    let remap = |nodes: &mut Vec<Node>| {
        nodes.retain_mut(|n| match orig.get(n) {
            Some(&o) => {
                *n = o;
                true
            }
            None => false,
        });
    };
    out.regions
        .iter_mut()
        .filter(|g| {
            g.kind == RegionKind::RegionBody
                || g.kind == RegionKind::RegionBox && g.part == d.pkg.document_part_name()
        })
        .for_each(|g| remap(&mut g.paragraphs));
    out.blocks.iter_mut().for_each(|b| remap(&mut b.paragraphs));
    Ok(Some(out))
}

/// settle_copy settles the private copy x with o, and reports false when it
/// cannot be settled.
fn settle_copy(
    x: &docx_model::XML,
    o: &docx_revise::Options,
) -> std::result::Result<bool, gostd::Error> {
    let Some(root) = x.root() else {
        return Ok(true);
    };
    let h = ooxml_edit::private(&docx_edit::format(), root);
    match docx_revise::settle(&h, docx_revise::scope(x), o) {
        Ok(_) => Ok(true),
        Err(err) if err.is(&err_settle()) => Ok(false),
        Err(err) => Err(err),
    }
}

/// settledMain is a settled copy of the main document (settleMain).
pub(crate) struct SettledMain {
    /// cp is the settled copy read renders the view from.
    pub(crate) cp: Rc<docx_model::XML>,
    /// orig maps each paragraph of the copy that has an address to the
    /// source paragraph whose address read shows for it.
    pub(crate) orig: HashMap<Node, Node>,
    /// parts maps each paragraph of the copy to the source paragraphs
    /// whose content it holds, in order: its own alone, unless settling
    /// joined others into it (a paragraph mark the view removes).
    pub(crate) parts: HashMap<Node, Vec<Node>>,
}

/// settleMain settles a private copy of the main document for view v
/// (Final accepts every revision, Original rejects them), recording for
/// each paragraph of the copy the source paragraph whose address read
/// shows for it and the source paragraphs whose content it holds. It
/// reports false, with no error, when no copy can be settled; read then
/// renders the view from the unsettled document.
pub(crate) fn settle_main(
    d: &docx_model::Document,
    v: View,
) -> std::result::Result<Option<SettledMain>, gostd::Error> {
    // Without a copy the caller renders unsettled, as docxdriver does.
    let Ok(cp) = d.pkg.document_xml().and_then(|b| docx_model::parse_xml(&b)) else {
        return Ok(None);
    };
    let Some(mut settled) = settle_paired(&cp, &d.xml.all_paragraphs(), v)? else {
        return Ok(None);
    };
    let source = d.para_ids();
    settled.orig.retain(|_, o| source.ids.contains_key(o));
    let Paired { orig, parts } = settled;
    Ok(Some(SettledMain { cp, orig, parts }))
}

/// Paired is what became of the paragraphs of a settled copy: orig and
/// parts as SettledMain has them, orig for every paragraph.
struct Paired {
    orig: HashMap<Node, Node>,
    parts: HashMap<Node, Vec<Node>>,
}

/// settle_paired settles cp, a fresh copy of the part whose paragraphs are
/// originals, for view v. It gives nothing when the copy cannot be settled.
fn settle_paired(
    cp: &docx_model::XML,
    originals: &[Node],
    v: View,
) -> std::result::Result<Option<Paired>, gostd::Error> {
    let copies = cp.all_paragraphs();
    if originals.len() != copies.len() {
        return Ok(None);
    }
    let pairs = || copies.iter().copied().zip(originals.iter().copied());
    let orig: HashMap<Node, Node> = pairs().collect();
    let orig = Rc::new(RefCell::new(orig));
    let parts: HashMap<Node, Vec<Node>> = pairs().map(|(c, o)| (c, vec![o])).collect();
    let parts = Rc::new(RefCell::new(parts));
    let (orig_moved, parts_joined) = (orig.clone(), parts.clone());
    let o = docx_revise::Options {
        accept: v == View::Final,
        join: Some(Rc::new(move |_, survivor, absorbed, _| {
            // The absorbed paragraph leaves the copy: its list moves.
            let mut parts = parts_joined.borrow_mut();
            let mut all = parts.remove(&absorbed).unwrap_or_default();
            all.append(parts.entry(survivor).or_default());
            parts.insert(survivor, all);
            Ok(())
        })),
        moved: Some(Rc::new(move |from, to| {
            let mut orig = orig_moved.borrow_mut();
            if let Some(&o) = orig.get(&from) {
                orig.insert(to, o);
            }
        })),
        drop_emptied_links: true,
        ..Default::default()
    };
    if !settle_copy(cp, &o)? {
        return Ok(None);
    }
    Ok(Some(Paired {
        orig: orig.take(),
        parts: parts.take(),
    }))
}
