use crate::*;
use std::collections::HashMap;
use vsdx_doc::Document;

/// The hint of an address of `kind` (a page or a master) that the drawing
/// `input` does not have: those it has. None for a drawing that cannot be
/// read.
pub fn exist(input: &[u8], kind: vsdx_vsd::Kind) -> Option<String> {
    let (_pkg, d, _) = open_doc(input).ok()?;
    Some(exist_in(&d, kind))
}

/// `exist` for an open drawing. Pages that share an ID are told apart as
/// read does (page5, page5~2).
pub(crate) fn exist_in(d: &Document, kind: vsdx_vsd::Kind) -> String {
    if kind == vsdx_vsd::KIND_MASTER {
        let masters = d.masters.borrow();
        let ids: Vec<String> = masters.iter().map(|m| vsdx_vsd::master_id(m.id)).collect();
        return cli::exist("masters", &ids);
    }
    let mut seen = HashMap::new();
    let pages = d.pages.borrow();
    let ids: Vec<String> = pages
        .iter()
        .map(|p| {
            let n = seen.entry(p.id).or_insert(0);
            *n += 1;
            vsdx_vsd::page_id(p.id, *n)
        })
        .collect();
    cli::exist("pages", &ids)
}
