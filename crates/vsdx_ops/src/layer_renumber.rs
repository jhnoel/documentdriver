use crate::*;
use gostd::Result;
use gostd::strconv::itoa;
use std::collections::{BTreeMap, BTreeSet};
use vsdx_edit::{EditCell, LayerEdit};
use vsdx_vsd as vsd;

/// renumberPageLayers writes want as the layers of page, renumbered:
/// the layer at place i of want gets index i (a kept layer moves from
/// its stored index, a new layer takes its place), the Layer rows are
/// stored in that order, removed layers are deleted, and every
/// membership of the page that names a renumbered or deleted layer is
/// rewritten (renumberMembers). Every refusal is found before anything
/// is written.
pub(crate) fn renumber_page_layers(
    ws: &vsdx_edit::Workspace,
    r: &vsdx_inherit::Resolver,
    page: &str,
    st: &PageLayerState,
    want: &[LayerSpec],
    by_index: &BTreeMap<i64, i64>,
    removed: &[vsdx_inherit::Layer],
) -> Result<()> {
    // stored index -> new index
    let to: BTreeMap<i64, i64> = want
        .iter()
        .enumerate()
        .filter_map(|(i, l)| Some((l.index?, i as i64)))
        .collect();
    let gone: BTreeSet<i64> = removed.iter().map(|l| l.index).collect();
    let edits = layer_edits(&ws.doc(), page, st, want, by_index, &mut |i| i)?;
    let writes = member_rewrites(ws, r, page, &to, &gone, want.len() as i64)?;
    // Removals and cell edits name rows by their stored index; the
    // rows are then renumbered, and new rows, whose indices only the
    // renumbered rows leave free, are added and put in place.
    let mut first: Vec<LayerEdit> = removed
        .iter()
        .map(|l| LayerEdit {
            ix: l.index,
            remove: true,
            ..Default::default()
        })
        .collect();
    let (added, changed): (Vec<LayerEdit>, Vec<LayerEdit>) = edits.into_iter().partition(|e| e.new);
    first.extend(changed);
    ws.set_layers(page, &first)?;
    ws.renumber_layers(page, &to)?;
    if !added.is_empty() {
        ws.set_layers(page, &added)?;
        ws.renumber_layers(page, &BTreeMap::new())?;
    }
    write_members(ws, &writes)
}

/// memberWrite is one LayerMember value to store on a shape.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct MemberWrite {
    pub(crate) addr: String,
    pub(crate) value: String,
}

/// memberRewrites returns the LayerMember values that keep every
/// object of page on the same layers when the layers' indices change
/// as to says (stored index -> new index) and the layers in gone are
/// deleted: each index token is mapped, a token of a deleted layer is
/// dropped, and other tokens are kept. Only objects whose value
/// changes are listed. Refused at layers, operation_failed, and
/// checked over the whole page before any write: an object naming an
/// index with no layer row that is below below (renumbering would
/// make it name another layer); objects whose membership comes from
/// their master (rewriting it would store it on each object, pinning
/// an inherited value; up to ten named); an object's own LayerMember
/// bound to a formula (the formula refusal form); a container, list or
/// callout (shapeRefusal).
pub(crate) fn member_rewrites(
    ws: &vsdx_edit::Workspace,
    r: &vsdx_inherit::Resolver,
    page: &str,
    to: &BTreeMap<i64, i64>,
    gone: &BTreeSet<i64>,
    below: i64,
) -> Result<Vec<MemberWrite>> {
    let a = vsd::parse(page)?;
    let (_, root) = page_contents(ws, &a)?;
    let mut writes = Vec::new();
    let mut inherited: Vec<String> = Vec::new();
    let mut refusal: Option<gostd::Error> = None;
    let key = vsdx_sheet::shape_cell(vsd::CELL_LAYER_MEMBER);
    walk_page_shapes(root, page, &mut |addr, n| {
        if refusal.is_some() {
            return;
        }
        let sh = text_shape_of(n);
        let Some((cell, origin)) = r.cell(Some(&sh), &key) else {
            return;
        };
        let (value, changed, dangling) = renumbered_member(&cell.v, to, gone);
        if dangling >= 0 && dangling < below {
            let e = cli::err!(cli::CODE_OPERATION_FAILED, "layers", "{addr} names layer index {dangling}, which has no layer row: renumbering {page}'s layers would make it name another layer")
                .with_hint("keep the layers' order and delete only the last layers, or set the object's layers first (object.set layers)");
            refusal = Some(e.into());
            return;
        }
        if !changed {
            return;
        }
        if origin != vsdx_inherit::LOCAL && origin != vsdx_inherit::INHERITED {
            inherited.push(addr.to_string());
            return;
        }
        let checked =
            if cell.has_f && cell.f != vsd::FORMULA_INHERITED && cell.f != vsd::FORMULA_NONE {
                formula_refusal(
                    addr,
                    "layers",
                    &[FormulaCell {
                        name: vsd::CELL_LAYER_MEMBER.to_string(),
                        formula: cell.f.into_owned(),
                    }],
                )
            } else {
                shape_refusal(r, Some(&sh), addr, "layers", false)
            };
        match checked {
            Err(err) => refusal = Some(err),
            Ok(()) => writes.push(MemberWrite {
                addr: addr.to_string(),
                value,
            }),
        }
    });
    if let Some(err) = refusal {
        return Err(err);
    }
    if !inherited.is_empty() {
        let shown = &inherited[..inherited.len().min(10)];
        let more = match inherited.len() - shown.len() {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        return Err(cli::err!(cli::CODE_OPERATION_FAILED, "layers", "{}{more} take their layers from their masters: renumbering {page}'s layers would store a membership on each object", shown.join(", "))
            .with_hint("set those objects' layers first (object.set layers stores them on the object)")
            .into());
    }
    Ok(writes)
}

/// renumberedMember returns the LayerMember value v with each index
/// token mapped through to, the tokens of layers in gone dropped and
/// other tokens kept, ";"-joined, and whether it differs from v's
/// tokens. Dangling is the first index token that names no layer (in
/// neither to nor gone), -1 when there is none.
pub(crate) fn renumbered_member(
    v: &str,
    to: &BTreeMap<i64, i64>,
    gone: &BTreeSet<i64>,
) -> (String, bool, i64) {
    let mut dangling = -1;
    let mut changed = false;
    let mut toks: Vec<String> = Vec::new();
    for tok in vsdx_inherit::member_tokens(v) {
        let mut tok = tok.to_string();
        if let Some(ix) = vsdx_inherit::member_index(&tok) {
            if gone.contains(&ix) {
                changed = true;
                continue;
            }
            match to.get(&ix) {
                Some(&nx) if nx != ix => {
                    changed = true;
                    tok = itoa(nx);
                }
                Some(_) => {}
                None if dangling < 0 => dangling = ix,
                None => {}
            }
        }
        toks.push(tok);
    }
    (toks.join(";"), changed, dangling)
}

/// writeMembers stores each write's value as its shape's own
/// LayerMember.
pub(crate) fn write_members(ws: &vsdx_edit::Workspace, writes: &[MemberWrite]) -> Result<()> {
    for w in writes {
        ws.set_cells(
            &w.addr,
            &[EditCell {
                n: vsd::CELL_LAYER_MEMBER.to_string(),
                v: w.value.clone(),
                ..Default::default()
            }],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_tokens_follow_their_layers() {
        let to = BTreeMap::from([(0, 1), (1, 0), (2, 2)]);
        let gone = BTreeSet::from([3]);
        let got = |v: &str| renumbered_member(v, &to, &gone);
        assert_eq!(got("0;1"), ("1;0".to_string(), true, -1));
        assert_eq!(got(" 2 ;; x"), ("2;x".to_string(), false, -1));
        assert_eq!(got("3"), (String::new(), true, -1));
        assert_eq!(got("2;9;7;3"), ("2;9;7".to_string(), true, 9));
    }
}
