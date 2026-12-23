//! What a plan leaves alone: the units it does not target.
use crate::*;
use ooxml_tree::{Document, Kind, Node};
use plan::Units;
use std::result::Result;

/// sides are the original and changed documents of part in the packages at
/// src and dst.
fn sides(src: &str, dst: &str, part: &str) -> Result<(Document, Document), String> {
    let find = |path: &str| -> Result<Vec<u8>, String> {
        parts(path)
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|(n, _)| is_part(n, part))
            .map(|(_, b)| b)
            .ok_or(format!("no part {part} in {path}"))
    };
    let a = ooxml_tree::parse(&find(src)?).map_err(|e| e.to_string())?;
    let b = ooxml_tree::parse(&find(dst)?)
        .map_err(|e| format!("{part} does not parse after the plan: {e}"))?;
    Ok((a, b))
}

/// untargeted fails unless the package at dst differs from src only in
/// part, and in part only in the own bytes of units for which owns
/// reports true (in src): every other unit, and the document outside its
/// units, keeps its own bytes (nested units masked), in the same order. A
/// part without units may change as a whole.
pub fn untargeted(
    src: &str,
    dst: &str,
    part: &str,
    units: &dyn Units,
    owns: &dyn Fn(Node) -> bool,
) -> Result<(), String> {
    same_parts(src, dst, part)?;
    let (a, b) = sides(src, dst, part)?;
    if !units.has_units(a) {
        return Ok(());
    }
    let (ua, ub) = (unit_list(a, units), unit_list(b, units));
    if ua.len() != ub.len() {
        return Err(format!("{part}: {} units became {}", ua.len(), ub.len()));
    }
    let mut errs = Vec::new();
    for (k, (&x, &y)) in ua.iter().zip(&ub).enumerate() {
        if k > 0 && owns(x) {
            continue;
        }
        if own_bytes(x, units, MARK) != own_bytes(y, units, MARK) {
            let what = if k > 0 {
                units.describe(x)
            } else {
                "the document outside its units".into()
            };
            errs.push(format!("{part}: untargeted {what} changed"));
        }
    }
    join(errs)
}

/// kept is the untargeted law for an operation that may remove or merge
/// the units it targets (settling a paragraph's revisions can join it
/// with the next one, or remove it): in part, every unit of src for which
/// owns reports false keeps its own bytes in dst, in the same order, and
/// so does the document outside its units; units owns reports true may
/// change, go or merge, and dst may hold units between the kept ones.
/// Own bytes are compared with nested units left out entirely (not
/// masked), so a container whose owned child went still compares equal.
/// Other parts are not compared; use same_parts for them.
pub fn kept(
    src: &str,
    dst: &str,
    part: &str,
    units: &dyn Units,
    owns: &dyn Fn(Node) -> bool,
) -> Result<(), String> {
    let (a, b) = sides(src, dst, part)?;
    if !units.has_units(a) {
        return Ok(());
    }
    let (ua, ub) = (unit_list(a, units), unit_list(b, units));
    let own = |n: Node| own_bytes(n, units, b"");
    if own(ua[0]) != own(ub[0]) {
        return Err(format!("{part}: the document outside its units changed"));
    }
    let mut rest = ub[1..].iter();
    for &u in ua[1..].iter().filter(|&&u| !owns(u)) {
        let want = own(u);
        if !rest.any(|&n| own(n) == want) {
            return Err(format!(
                "{part}: untargeted {} changed or moved",
                units.describe(u)
            ));
        }
    }
    Ok(())
}

/// MARK stands for a nested unit in a unit's own bytes.
const MARK: &[u8] = b"\x00unit\x00";

/// unit_list returns the document node followed by its units in document
/// order.
fn unit_list(doc: Document, units: &dyn Units) -> Vec<Node> {
    let mut out = vec![doc.node()];
    if let Some(root) = doc.root() {
        root.walk(&mut |n| {
            if n.kind() == Kind::ElementNode && units.is_unit(n) {
                out.push(n);
            }
            true
        });
    }
    out
}

/// own_bytes serialises n with each nested unit replaced by mark.
fn own_bytes(n: Node, units: &dyn Units, mark: &[u8]) -> Vec<u8> {
    /// walk appends n; top is the unit itself. The tokenizer caps nesting.
    fn walk(n: Node, top: bool, units: &dyn Units, mark: &[u8], b: &mut Vec<u8>) {
        let element = n.kind() == Kind::ElementNode;
        if !element && n.kind() != Kind::DocumentNode {
            b.extend(n.raw());
            return;
        }
        if !top && element && units.is_unit(n) {
            b.extend(mark);
            return;
        }
        if element {
            b.extend(&*n.start_tag());
        }
        for c in n.children_seq() {
            walk(c, false, units, mark, b);
        }
        if element {
            b.extend(&*n.end_tag());
        }
    }
    let mut b = Vec::new();
    walk(n, true, units, mark, &mut b);
    b
}
