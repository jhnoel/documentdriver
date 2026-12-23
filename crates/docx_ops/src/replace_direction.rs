//! A text direction read does not show is kept by a rewrite: a run's
//! (w:rtl) by the new run that takes its place (build's keptForNewText),
//! a wrapper's (w:bdo, w:dir) by writing the new text inside it. New text
//! that would take the place of text inside and outside such a wrapper is
//! refused: neither place keeps both directions.

use crate::*;
use docx_html::{Atom, AtomKind, BrKind, RunSeed};
use docx_model::View;
use ooxml_tree::Node;
use std::rc::Rc;

/// setsDirection reports whether n is a wrapper that gives the text in it
/// a direction: w:bdo (forced) or w:dir (embedded).
pub(crate) fn sets_direction(n: Node) -> bool {
    docx_model::is_w(n, "bdo") || docx_model::is_w(n, "dir")
}

/// directionOf is the innermost wrapper around n that gives it a
/// direction (setsDirection), or None. The walk ends at n's paragraph.
pub(crate) fn direction_of(n: impl Into<Option<Node>>) -> Option<Node> {
    std::iter::successors(n.into(), |n| n.parent())
        .take_while(|n| !docx_model::is_w(*n, "p"))
        .find(|n| sets_direction(*n))
}

/// directionBeside is the direction wrapper of paragraph p that text
/// inserted beside its content n goes into: the innermost around n, with
/// only wrappers that keep their identity between it and p, and no
/// hyperlink unless linked is set (the inserted text links where the
/// text beside it does). None for none.
pub(crate) fn direction_beside(p: Node, n: Option<Node>, linked: bool) -> Option<Node> {
    let mut c = None;
    for n in std::iter::successors(n, |n| n.parent()).take_while(|n| *n != p) {
        if c.is_none() {
            c = Some(n).filter(|n| sets_direction(*n));
        } else if !keeps_identity(n) {
            return None;
        } else if docx_model::is_w(n, "hyperlink") && !linked {
            c = None;
        }
    }
    c
}

/// losesDirection reports whether text written into wrapper c (None: the
/// paragraph itself) in place of the units olds loses the direction of
/// one of them: a wrapper that gives it one does not hold c.
pub(crate) fn loses_direction(olds: &[Unit], c: Option<Node>) -> bool {
    olds.iter()
        .filter_map(|u| direction_of(unit_node(u)))
        .any(|d| !within(c, d))
}

/// refuseDirection is the refusal, at field, of text that would take the
/// place of text inside and outside a direction wrapper.
pub(crate) fn refuse_direction(field: &str, id: &str) -> gostd::Error {
    reject(
        "operation_failed",
        field,
        format!(
            "blocked in paragraph {id}: the new text would replace text that has a text direction of its own (w:bdo or w:dir) in one piece with text around it, and lose that direction — change the text on each side by itself, with text.replace"
        ),
    )
}

/// sharedDirection is the direction wrapper that holds all the text old
/// of paragraph p, where the content atoms written in its place goes
/// (directionBeside), or None: there is none, or atoms sends back existing
/// content, which keeps its own place.
pub(crate) fn shared_direction(p: Node, old: &[Unit], atoms: &[Atom]) -> Option<Node> {
    if atoms.iter().any(is_kept) {
        return None;
    }
    let c = direction_beside(p, unit_node(old.first()?), false)?;
    old.iter()
        .all(|u| direction_of(unit_node(u)) == Some(c))
        .then_some(c)
}

/// currentUnits lists the text of paragraph p's current view, one unit
/// per character with its run, for content oldUnits does not follow: it
/// aligns new text with the runs it replaces and keeps none of them.
pub(crate) fn current_units(p: Node) -> Vec<Unit> {
    let para = docx_span::read(p);
    let mut out = Vec::new();
    for (i, s) in para.segs.iter().enumerate() {
        if !para.shows(View::Current, i as i64) {
            continue;
        }
        let ctx = Rc::new(UnitCtx {
            run: s.run,
            ..Default::default()
        });
        out.extend(s.text.chars().map(|r| {
            let (kind, r) = match r {
                '\t' => (AtomKind::AtomTab, '\0'),
                '\n' => (AtomKind::AtomBr, '\0'),
                docx_span::OBJECT => (AtomKind::AtomOpaque, '\0'),
                r => (AtomKind::AtomChar, r),
            };
            Unit {
                kind: Some(kind),
                br: BrKind::default(),
                r,
                off: 0,
                leaf: Some(s.leaf),
                ctx: ctx.clone(),
            }
        }));
    }
    out
}

/// seedDirection seeds atoms, new content that replaces the current text
/// old of a paragraph oldUnits does not follow, where the run at their
/// place sets a direction (w:rtl), with seed_of that run; the rest stays
/// unseeded.
pub(crate) fn seed_direction(
    old: &[Unit],
    atoms: &[Atom],
    mut seed_of: impl FnMut(Option<Node>) -> Option<Rc<RunSeed>>,
) -> Vec<Atom> {
    if !any_directed(old) {
        return atoms.to_vec();
    }
    let news = new_units(atoms);
    let (n_o, n_n) = (old.len(), news.len());
    let (pre, suf) = text_ends(old, &news, 0, 0);
    seeded_atoms(&news, 0, n_n, |j| {
        let i = aligned_unit(j as i64, pre as i64, suf as i64, n_o as i64, n_n as i64);
        let run = old.get(usize::try_from(i).ok()?)?.ctx.run;
        run_directed(run).then(|| seed_of(run)).flatten()
    })
}

/// textEnds extends the common start pre and end suf of the existing units
/// old and the new units news over the units whose text alone is the same,
/// whatever their formatting: a run's direction goes with its text.
pub(crate) fn text_ends(old: &[Unit], news: &[Unit], pre: usize, suf: usize) -> (usize, usize) {
    let same = |(n, o): &(&Unit, &Unit)| n.kind == o.kind && n.r == o.r;
    let (o, n) = (&old[pre..old.len() - suf], &news[pre..news.len() - suf]);
    let more = n.iter().zip(o).take_while(same).count();
    let (o, n) = (&o[more..], &n[more..]);
    let after = n.iter().rev().zip(o.iter().rev()).take_while(same).count();
    (pre + more, suf + after)
}

/// anyDirected reports whether the run of one of the existing units old
/// sets its text's direction (runDirected).
pub(crate) fn any_directed(old: &[Unit]) -> bool {
    old.iter().any(|u| run_directed(u.ctx.run))
}

/// runDirected reports whether run r (None: false) sets its text's
/// direction itself (w:rtl, on or off).
pub(crate) fn run_directed(r: Option<Node>) -> bool {
    sets_rtl(r.and_then(|r| docx_model::child_w(r, "rPr")))
}

/// setsRTL reports whether run properties rpr (None: false) set a text
/// direction (w:rtl, on or off).
pub(crate) fn sets_rtl(rpr: Option<Node>) -> bool {
    rpr.and_then(|rpr| docx_model::child_w(rpr, "rtl"))
        .is_some()
}

/// seededAtoms are the atoms of the units news[from:to], each character,
/// tab and break seeded with seed_at its index; the characters of one atom
/// with one seed stay one atom.
pub(crate) fn seeded_atoms(
    news: &[Unit],
    from: usize,
    to: usize,
    mut seed_at: impl FnMut(usize) -> Option<Rc<RunSeed>>,
) -> Vec<Atom> {
    let mut out = Vec::new();
    let mut j = from;
    while j < to {
        let u = &news[j];
        j += 1;
        let Some(a) = u.ctx.atom.as_deref() else {
            continue;
        };
        let mut seed = a.seed.clone();
        let mut text = a.text.as_str();
        if matches!(
            a.kind,
            AtomKind::AtomChar | AtomKind::AtomTab | AtomKind::AtomBr
        ) {
            seed = seed_at(j - 1);
        }
        if a.kind == AtomKind::AtomChar {
            // The characters of one atom with one seed stay one atom.
            while j < to && Rc::ptr_eq(&news[j].ctx, &u.ctx) && same_seed(&seed_at(j), &seed) {
                j += 1;
            }
            let end = news
                .get(j)
                .filter(|n| Rc::ptr_eq(&n.ctx, &u.ctx))
                .map_or(text.len(), |n| n.off as usize);
            text = text.get(u.off as usize..end).unwrap_or_default();
        }
        // Every field but the text, which an atom of several seeds shares.
        out.push(Atom {
            kind: a.kind,
            fmt: a.fmt.clone(),
            fmt_pending: a.fmt_pending.clone(),
            br: a.br,
            ins: a.ins.clone(),
            del: a.del.clone(),
            link: a.link.clone(),
            field: a.field.clone(),
            text: text.into(),
            seed,
            atom_object: a.atom_object.clone(),
        });
    }
    out
}
