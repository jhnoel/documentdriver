use gostd::Result;
use ooxml_tree::{Kind, Node};
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;

use crate::*;

// Restoring the input's bytes (R2(b)): within one plan, a property set
// to a new value and then back to the value the input held must write
// nothing, so the second write puts back the input's own bytes for the
// property, not the codec's form of the value (rot="0" where the input
// had no rot, a line width kept on an invisible line, an alternative
// text re-escaped, an a:noFill without its space).
//
// One mechanism serves every codec: after Set has written want, each
// region of the object that the codec alone writes and reads is put
// back to its input form (core Handle.OriginalBranch) when it differs, and
// kept so only if every branch still shows want; else it is taken back.
// Reading decides, in the object's real context (inheritance, groups),
// so a restore never changes what read shows. A region is the codec's
// alone: no other operation writes in it, except where the region names
// the attributes and children it owns, and then the rest of the element
// must already be as the input stored it, or the region is left as
// written (a move made in the same plan keeps its transform as written).

/// region is one part of an object that one codec writes: an element
/// found from the object's element, the same way in the live tree and in
/// the object's input form.
#[derive(Copy, Clone)]
pub(crate) struct Region {
    /// find returns the region's element under object element e, nil when
    /// there is none.
    pub(crate) find: fn(Node) -> Option<Node>,
    /// part is set when the codec owns only some of the element: the
    /// attributes attrs and the children named in kids (by local name).
    /// The element's other attributes and children must match the input
    /// for the region to be restored.
    pub(crate) part: bool,
    pub(crate) attrs: &'static [&'static str],
    pub(crate) kids: &'static [&'static str],
}

impl Region {
    /// owns reports whether node c, a child of the region's element, is the
    /// codec's.
    pub(crate) fn owns(&self, c: Node) -> bool {
        c.kind() == Kind::ElementNode && self.kids.contains(&c.local())
    }

    /// restorable reports whether element cur may be replaced by orig, its
    /// input form: the whole element is the codec's, or what the codec does
    /// not own (attributes outside attrs, children outside kids, the
    /// whitespace between children) is the same in both.
    pub(crate) fn restorable(&self, cur: Node, orig: Node) -> bool {
        if !self.part {
            return true;
        }
        let mut skip = |q: &str| self.attrs.contains(&q);
        if cur.start_tag_without(&mut skip) != orig.start_tag_without(&mut skip) {
            return false;
        }
        let unowned = |mut n: Option<Node>| {
            while let Some(c) = n
                && self.owns(c)
            {
                n = c.next_sibling();
            }
            n
        };
        let (mut a, mut b) = (unowned(cur.first_child()), unowned(orig.first_child()));
        while let (Some(x), Some(y)) = (a, b) {
            if x.raw() != y.raw() {
                return false;
            }
            (a, b) = (unowned(x.next_sibling()), unowned(y.next_sibling()));
        }
        a.is_none() && b.is_none()
    }
}

/// follow returns the element at path under e, nil when there is none.
pub(crate) fn follow(e: Node, path: &edit::Path) -> Option<Node> {
    path.0
        .iter()
        .try_fold(e, |e, n| e.elements_seq().find(|&c| n.matches(c)))
}

/// fillElems are the members of the shape properties' fill choice.
pub(crate) const FILL_ELEMS: &[&str] = &[
    "noFill",
    "solidFill",
    "gradFill",
    "blipFill",
    "pattFill",
    "grpFill",
];

/// fillMember returns the fill choice member of object e's shape
/// properties (p:spPr, or p:grpSpPr of a group), nil when it has none.
pub(crate) fn fill_member(e: Node) -> Option<Node> {
    let pp = edit::p(if e.local() == "grpSp" {
        "grpSpPr"
    } else {
        "spPr"
    });
    let props = follow(e, &ooxml_edit::Path(vec![pp]))?;
    props.elements_seq().find(|&c| {
        pptx_derive::is(c, pptx_derive::DML, c.local()) && FILL_ELEMS.contains(&c.local())
    })
}

/// xfrmOf returns object e's own transform element, nil when it has none.
pub(crate) fn xfrm_of(e: Node) -> Option<Node> {
    follow(e, &xfrm_path(e).ok()?)
}

/// cNvPrAttr is the region of one cNvPr attribute.
pub(crate) fn c_nv_pr_attr(name: &'static [&'static str; 1]) -> Option<Region> {
    Some(Region {
        find: edit::c_nv_pr_of,
        part: true,
        attrs: name,
        kids: &[],
    })
}

/// regions are the parts of an object each codec alone writes, by codec
/// name (at most one each). A codec not listed restores nothing: its
/// writes stay as written.
pub(crate) fn regions(codec: &str) -> Option<Region> {
    let whole = |find| {
        Some(Region {
            find,
            part: false,
            attrs: &[],
            kids: &[],
        })
    };
    match codec {
        // The transform's attributes and its offset and extent; a group's
        // child space (a:chOff, a:chExt) is not the codec's, so a group
        // whose child space the plan changed keeps its transform as written.
        "transform" => Some(Region {
            find: xfrm_of,
            part: true,
            attrs: &["rot", "flipH", "flipV"],
            kids: &["off", "ext"],
        }),
        "line" => whole(|e| follow(e, &PATH_LN)),
        "fill" => whole(fill_member),
        "descr" => c_nv_pr_attr(&["descr"]),
        "title" => c_nv_pr_attr(&["title"]),
        "name" => c_nv_pr_attr(&["name"]),
        "hidden" => c_nv_pr_attr(&["hidden"]),
        "tx_box" => Some(Region {
            find: |e| follow(e, &PATH_C_NV_SP_PR),
            part: true,
            attrs: &["txBox"],
            kids: &[],
        }),
        "text" => Some(Region {
            find: |e| follow(e, &PATH_BODY_PR),
            part: true,
            attrs: pptx_derive::BODY_ATTRS,
            kids: &["noAutofit", "normAutofit", "spAutoFit"],
        }),
        _ => None,
    }
}

/// restore puts back, region by region, the input's form of each part of
/// the object the codec named owns, where it differs from what Set wrote,
/// keeping it only while shows reports that every branch still shows the
/// value written. It changes nothing in an object the plan made or has
/// not changed. A region that cannot be put back is left as written: the
/// value is right either way, only its bytes differ.
pub(crate) fn restore(h: &Handle, codec: &str, shows: &mut dyn FnMut() -> bool) -> Result<()> {
    let Some(r) = regions(codec) else {
        return Ok(());
    };
    let mut origs = Vec::new();
    for i in 0..h.branches() {
        if !h.elem(i).modified() {
            continue;
        }
        if let Some(o) = h.original_branch(i)? {
            origs.push((i, o));
        }
    }
    // What was written, to put back when the restore shows otherwise.
    let mut done = Vec::new();
    for (i, o) in origs {
        let (Some(cur), Some(was)) = ((r.find)(h.elem(i)), (r.find)(o)) else {
            continue;
        };
        let (written, input) = (cur.raw(), was.raw());
        if written == input || !r.restorable(cur, was) {
            continue;
        }
        // One that cannot be put back is left as written.
        if let Ok(put) = replace_by(h, cur, &input) {
            done.push((put, written));
        }
    }
    if !done.is_empty() && !shows() {
        for (put, written) in done.iter().rev() {
            replace_by(h, *put, written)?;
        }
    }
    Ok(())
}

/// replaceBy replaces element cur of the handle's object with the element
/// parsed from raw, with the namespace bindings in scope at cur, and
/// returns it. It changes nothing when raw is not one element the schema
/// allows there.
pub(crate) fn replace_by(h: &Handle, cur: Node, raw: &[u8]) -> Result<Node> {
    let nodes = h.workspace().parse(cur, raw, &Default::default())?;
    let [n] = nodes[..] else {
        gostd::bail!("not one element");
    };
    h.replace_with(cur, n)?;
    Ok(n)
}
