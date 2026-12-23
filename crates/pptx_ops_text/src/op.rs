use crate::*;
use gostd::{bail, errorf};
use ooxml_edit::Path;
use ooxml_tree::Node;
use pptx_derive::{DML, REL, attr_ns, is};
use pptx_ops_edit::{a, p};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Object is what the text operations need from an edit.Handle, which
/// implements it (ReplaceParagraphs is the mutator the text operations
/// added to it).
pub trait Object {
    /// Branches returns the number of mc:AlternateContent branch elements
    /// of the object (1 outside mc:AlternateContent).
    fn branches(&self) -> i64;
    /// Elem returns the element of branch i (0 is the projected branch)
    /// for reading.
    fn elem(&self, i: i64) -> Node;
    /// Ensure makes sure the element at parent has a child named c, in
    /// every branch, placed in schema order (edit.Handle.Ensure).
    fn ensure(
        &self,
        parent: &ooxml_edit::Path,
        c: &ooxml_edit::Name,
    ) -> std::result::Result<(), gostd::Error>;
    /// OriginalTextBody returns branch i's text body as the input held
    /// it, detached, for reading; nil when the input had none (the
    /// object or its text body is the plan's).
    fn original_text_body(&self, i: i64) -> std::result::Result<Option<Node>, gostd::Error>;
    /// ReplaceParagraphs replaces, in each branch i with frags[i] not nil,
    /// the children of the text body (TextBody) from its first a:p to its
    /// last a:p inclusive (whatever lies between them included) with the
    /// nodes parsed from frags[i]: a sequence of a:p elements whose
    /// prefixes are in scope at the p:txBody or declared on the elements
    /// themselves. When the p:txBody has no a:p, the nodes go after
    /// a:lstStyle, else after a:bodyPr. a:bodyPr and a:lstStyle are never
    /// touched. A nil frags[i] leaves branch i as it is. Nothing changes
    /// unless every listed branch can be changed: each must have a
    /// p:txBody with an a:bodyPr and each fragment must parse as one or
    /// more a:p elements.
    fn replace_paragraphs(
        &self,
        frags: &[Option<Vec<u8>>],
    ) -> std::result::Result<(), gostd::Error>;
    /// TextBody returns branch i's text body for reading (the object's
    /// p:txBody, or a table cell's a:txBody), nil when it has none.
    fn text_body(&self, i: i64) -> Option<Node>;
}

impl Object for pptx_ops_edit::Handle {
    fn branches(&self) -> i64 {
        self.handle.branches()
    }
    fn elem(&self, i: i64) -> Node {
        self.handle.elem(i)
    }
    fn ensure(
        &self,
        parent: &ooxml_edit::Path,
        c: &ooxml_edit::Name,
    ) -> std::result::Result<(), gostd::Error> {
        self.handle.ensure(parent, c)
    }
    fn original_text_body(&self, i: i64) -> std::result::Result<Option<Node>, gostd::Error> {
        pptx_ops_edit::Handle::original_text_body(self, i)
    }
    fn replace_paragraphs(
        &self,
        frags: &[Option<Vec<u8>>],
    ) -> std::result::Result<(), gostd::Error> {
        pptx_ops_edit::Handle::replace_paragraphs(self, frags)
    }
    fn text_body(&self, i: i64) -> Option<Node> {
        pptx_ops_edit::Handle::text_body(self, i)
    }
}

/// Rels is what text.set needs of the relationships of the object's part:
/// reading hyperlink targets (Ctx; colours are not displayed, so Color
/// returns ("", true)), finding or adding an external hyperlink
/// relationship, and removing relationships nothing refers to any more.
pub trait Rels: Ctx {
    /// Hyperlink returns the id of an external hyperlink relationship to
    /// target: an existing one with the same target (PowerPoint shares one
    /// among the runs of a link), else a new one with the next free id.
    fn hyperlink(&self, target: &str) -> std::result::Result<String, gostd::Error>;
    /// Prune removes each of the relationships rids that nothing in the
    /// part refers to any more.
    fn prune(&self, rids: &[String]) -> std::result::Result<(), gostd::Error>;
}

impl Rels for pptx_ops_edit::PartRels {
    fn hyperlink(&self, target: &str) -> std::result::Result<String, gostd::Error> {
        pptx_ops_edit::PartRels::hyperlink(self, target)
    }
    fn prune(&self, rids: &[String]) -> std::result::Result<(), gostd::Error> {
        pptx_ops_edit::PartRels::prune(self, rids)
    }
}

/// linkIDs returns the relationship ids of the click hyperlinks in body.
pub(crate) fn link_ids(body: impl Into<Option<Node>>) -> Vec<String> {
    fn walk(n: Node, out: &mut Vec<String>) {
        for c in n.elements_seq() {
            if is(c, DML, "hlinkClick") {
                out.extend(attr_ns(c, REL, "id").filter(|id| !id.is_empty()));
                continue;
            }
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    if let Some(body) = body.into() {
        walk(body, &mut out);
    }
    out
}

/// Set is text.set: it makes the object's text body show html. The
/// object's a:bodyPr and a:lstStyle are kept as they are; a shape without
/// a text body gets one with an empty a:bodyPr. When the body read shows
/// (the projected mc:AlternateContent branch) already shows html (colours
/// compared as written, not as displayed), nothing is touched, in any
/// branch. After writing it reads every branch back and fails with
/// ErrInexpressible unless each shows html. Without the part's
/// relationships, hyperlinks show as unresolved and none can be created:
/// see SetWith.
pub fn set(o: &dyn Object, html: &str) -> std::result::Result<(), gostd::Error> {
    set_with(o, html, None)
}

/// SetWith is Set with the relationships of the object's part (an
/// edit.PartRels from Handle.Rels), through which hyperlinks are read,
/// reused or added; relationships of links the body no longer holds are
/// removed when nothing else in the part refers to them. Equations are
/// addressed as equation:n (see SetAt).
pub fn set_with(
    o: &dyn Object,
    html: &str,
    rels: Option<Rc<dyn Rels>>,
) -> std::result::Result<(), gostd::Error> {
    set_at(o, html, rels, "", &[], &[])
}

/// SetAt is SetWith for the text of the address at (as RenderAt shows
/// it), with the equations the html leaves out listed in del. Each
/// equation of the projected branch must be sent back, as the placeholder
/// read shows (data-ref at/equation:n), exactly once, or listed in del,
/// which deletes it; anything else is a *RefError or a *MissingError, and
/// writes nothing. A placeholder keeps its equation's bytes wherever the
/// html places it.
///
/// Another branch holding the same equations follows every edit. A picture
/// of the text (PictureFallback, as PowerPoint writes it) is left as it is:
/// text written there would show on top of the picture. One without the
/// equations and no picture is written with the html's text alone. In both
/// every equation must stay, in its order: a delete or a reorder, which
/// would leave the branch showing what the choice no longer holds, fails
/// with ErrUnsupported.
///
/// A line feed in the html's text is written as a space (spaced).
///
/// also are other names of the text (an alias, $d, of an object the plan
/// made), which data-refs and del entries may use in place of at.
pub fn set_at(
    o: &dyn Object,
    html: &str,
    rels: Option<Rc<dyn Rels>>,
    at: &str,
    del: &[String],
    also: &[&str],
) -> std::result::Result<(), gostd::Error> {
    let mut want = parse_edit(html)?;
    let body0 = o.text_body(0);
    let eqs0 = eq_list(body0);
    let n0 = eqs0.len() as i64;
    let ats: Vec<String> = std::iter::once(&at)
        .chain(also)
        .map(|s| s.to_string())
        .collect();
    let gone = resolve(&mut want, &ats, n0, del)?;
    let want = spaced(body0, want);
    // Read shows the projected branch: html it already shows touches no
    // branch, even one that shows something else (an equation's picture
    // fallback, a choice with text of its own).
    if body0.is_some() && matches!(build_(body0, &want, rels.clone(), &gone), Ok((_, false))) {
        return Ok(());
    }
    let branches = o.branches();
    // What each branch is made to show.
    let mut wants = Vec::new();
    let pictures = picture_branches(o);
    for i in 0..branches {
        if i == 0 || same_equations(&eqs0, &eq_list(o.text_body(i))) {
            wants.push(want.clone());
            continue;
        }
        if !gone.is_empty() || !in_order(&want, n0) {
            let e = err_unsupported();
            bail!(wrap e; "{e}: the object's other mc:AlternateContent version does not hold the text's equations (PowerPoint keeps a picture of them there), so it cannot follow an equation's deletion or reordering");
        }
        wants.push(without_equations(&want));
    }
    if (0..)
        .zip(&pictures)
        .any(|(i, picture)| !picture && o.text_body(i).is_none())
    {
        o.ensure(&Path::default(), &p("txBody"))?;
        o.ensure(&Path(vec![p("txBody")]), &a("bodyPr"))?;
    }
    let mut frags: Vec<Option<Vec<u8>>> = Vec::new();
    let mut before = Vec::new();
    let none = BTreeMap::new();
    for ((i, want), &picture) in (0..).zip(&wants).zip(&pictures) {
        if picture {
            frags.push(None);
            continue;
        }
        let body = o.text_body(i);
        before.extend(link_ids(body));
        let g = if same_equations(&eqs0, &eq_list(body)) {
            &gone
        } else {
            &none
        };
        let (frag, changed) =
            build_(body, want, rels.clone(), g).map_err(|err| in_version(i, &err))?;
        if !changed {
            frags.push(None);
            continue;
        }
        // Sent back to what the input held: the input's own bytes.
        let orig =
            original_paras(o, i, body, want, rels.clone(), g).map_err(|err| in_version(i, &err))?;
        frags.push(Some(orig.unwrap_or(frag)));
    }
    if frags.iter().all(Option::is_none) {
        return Ok(());
    }
    o.replace_paragraphs(&frags)?;
    let ctx: Option<&dyn Ctx> = match &rels {
        Some(r) => Some(&**r),
        None => None,
    };
    for ((i, want), &picture) in (0..).zip(&wants).zip(&pictures) {
        if picture {
            continue;
        }
        let e = err_inexpressible();
        let Some(body) = o.text_body(i) else {
            return Err(in_version(
                i,
                &errorf!(wrap e; "{e}: the text body is missing after writing"),
            ));
        };
        // Equations are numbered where they now stand.
        let (got, k) = (key(&read_body_with(body, ctx)), key(&renumbered(want)));
        if got != k {
            return Err(in_version(
                i,
                &errorf!(wrap e; "{e}: the text reads back as {got}, want {k}"),
            ));
        }
    }
    if let Some(rels) = &rels
        && !before.is_empty()
    {
        rels.prune(&before)?;
    }
    Ok(())
}

/// ReplaceText is text.replace on an object: Replace in every branch,
/// which must hold the same number of matches, except a picture of the text
/// (PictureFallback), which is left as it is. It returns the number of
/// matches found (per branch). occurrence picks one match, counting from 1
/// (0: the only one). Replacing a text with itself checks the
/// matches and touches nothing.
pub fn replace_text(
    o: &dyn Object,
    find: &str,
    with: &str,
    all: bool,
    occurrence: i64,
) -> std::result::Result<i64, gostd::Error> {
    let mut frags = Vec::new();
    let mut n = -1;
    for (i, picture) in (0..).zip(picture_branches(o)) {
        if picture {
            frags.push(None);
            continue;
        }
        let Some(body) = o.text_body(i) else {
            return Err(in_version(i, &err_no_body()));
        };
        let (frag, k) =
            replace(body, find, with, all, occurrence).map_err(|err| in_version(i, &err))?;
        if n >= 0 && k != n {
            let e = pptx_ops_edit::err_branch();
            bail!(wrap e; "{e}: {n} matches in the text, {k} in the object's other mc:AlternateContent version");
        }
        n = k;
        frags.push(Some(frag));
    }
    if find == with {
        return Ok(n);
    }
    o.replace_paragraphs(&frags)?;
    Ok(n)
}

gostd::sentinel! {
    /// ErrNoBody is returned by text.replace on an object with no text body.
    pub fn err_no_body = "the object has no text body"
}

/// inVersion returns err for the projected mc:AlternateContent version
/// of an object (i 0, the one read shows) as it is, and for another
/// version i with that said, in the plan's terms (no branch number).
pub(crate) fn in_version(i: i64, err: &gostd::Error) -> gostd::Error {
    if i == 0 {
        return err.clone();
    }
    errorf!(wrap err; "in the object's other mc:AlternateContent version: {err}")
}
